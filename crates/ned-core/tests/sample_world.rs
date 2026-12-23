//! The expected results in `sample-world/README.md`.

use ned_core::{World, travel};
use std::path::Path;

fn world() -> World {
    World::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample-world")).unwrap()
}

fn found(w: &World, chapter: &str, text: &str) -> Vec<(Vec<String>, bool)> {
    let id = w.find(chapter).unwrap();
    w.mentions[id]
        .iter()
        .filter(|m| &w.note(id).text[m.range.clone()] == text)
        .map(|m| (m.candidates.iter().map(|c| w.note(*c).title.clone()).collect(), m.reason.is_some()))
        .collect()
}

#[test]
fn mentions() {
    let w = world();
    let one = "01 The Empty Loft";
    let two = "02 The Weight of Brass";
    for text in ["Tob", "Ilsa", "Ilsabet", "Stonecap", "the Toll Ledger"] {
        let hits = found(&w, one, text);
        assert!(!hits.is_empty() && hits.iter().all(|h| h.0.len() == 1), "{text}: {hits:?}");
    }
    assert!(found(&w, one, "gap").is_empty());
    assert!(found(&w, one, "bell").is_empty());
    assert!(found(&w, two, "the miller").is_empty());
    assert_eq!(found(&w, two, "the Bell")[0].0, ["The Ninth Bell"]);
    assert_eq!(found(&w, two, "the Tin Goose")[0].0, ["The Tin Goose"]);

    let first = found(&w, one, "Tobin");
    assert!(first.iter().all(|h| h.1 && h.0.len() == 2), "{first:?}");
    assert_eq!(first.last().unwrap().0[0], "Tobin Farrow");
    assert_eq!(found(&w, two, "Tobin")[0].0[0], "Tobin Dray");
}

#[test]
fn travel_times() {
    let w = world();
    let id = |n: &str| w.find(n).unwrap();
    let cases: [(&str, &str, &[&str], Option<&str>, f64, u32); 7] = [
        ("Stonecap Mill", "Pell", &["Walk"], None, 7.5, 1),
        ("Stonecap Mill", "Pell", &["Horse"], None, 3.75, 1),
        ("Stonecap Mill", "Tarn Abbey", &["Walk"], None, 8.75, 2),
        ("Stonecap Mill", "Tarn Abbey", &["Walk"], Some("Frost"), 18.75, 3),
        ("Stonecap Mill", "Tarn Abbey", &["Walk", "Boat"], None, 7.4, 1),
        ("Pell", "Tarn Abbey", &[], None, 5.625, 1),
        ("The Tin Goose", "Tarn Abbey", &[], None, 5.625, 1),
    ];
    for (from, to, modes, month, hours, days) in cases {
        let modes: Vec<String> = modes.iter().map(|m| m.to_string()).collect();
        let trip = travel::fastest(&w, id(from), id(to), &modes, month).unwrap();
        assert!((trip.hours - hours).abs() < 1e-6, "{from} to {to}: {}", trip.hours);
        assert_eq!(trip.days, days, "{from} to {to}");
    }
}

#[test]
fn checks() {
    let w = world();
    let mut got: Vec<_> = w.checks.iter().map(|c| c.title).collect();
    got.sort();
    assert_eq!(got, ["Broken link", "Date conflict", "Impossible travel", "No links", "One-way relation"], "{:#?}", w.checks);
}

#[test]
fn tags_families_and_residents() {
    use ned_core::{GroupBy, Kind};
    let w = world();
    let id = |n: &str| w.find(n).unwrap();
    assert_eq!(w.note(id("Maud Quillon")).tags, ["main", "suspect"]);
    assert_eq!(w.tag_colour("suspect"), "red");
    assert_eq!(w.tag_colour("blue"), "blue");
    assert_eq!(w.tag_colour("unknown"), "grey");

    let names = |place: &str| -> Vec<String> { w.residents(id(place)).iter().map(|r| w.note(r.person).title.clone()).collect() };
    assert_eq!(names("The Tin Goose"), ["Maud Quillon", "Nell Farrow"]);
    // Pell holds the inn, so its people count too.
    assert_eq!(names("Pell"), ["Maud Quillon", "Nell Farrow", "Tobin Farrow"]);

    let people: Vec<_> = w.notes.iter().filter(|n| n.kind == Kind::Person).map(|n| n.id).collect();
    let families: Vec<_> = w.group(&people, &GroupBy::Family).into_iter().map(|g| (g.0, g.1.len())).collect();
    assert_eq!(families, [("Dray".into(), 2), ("Farrow".into(), 2), ("Quillon".into(), 2)]);
}

#[test]
fn writing_tags_changes_one_line() {
    use ned_core::with_tags;
    let tags = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let note = "# A\n\n- Born: 1\n- Home: [[B]]\n\nText.\n";
    let tagged = with_tags(note, &tags(&["red"]));
    assert_eq!(tagged, "# A\n\n- Born: 1\n- Home: [[B]]\n- Tags: red\n\nText.\n");
    assert_eq!(with_tags(&tagged, &tags(&["red", "blue"])), tagged.replace("Tags: red", "Tags: red, blue"));
    assert_eq!(with_tags(&tagged, &[]), note);
    assert_eq!(with_tags("# A\n\n- Born: \n- Tags: \n", &tags(&["red"])), "# A\n\n- Born: \n- Tags: red\n");
    assert_eq!(with_tags("# A\n\nText.\n", &tags(&["red"])), "# A\n\n- Tags: red\n\nText.\n");
}

#[test]
fn rename_repairs_links() {
    let dir = std::env::temp_dir().join(format!("ned-rename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("places")).unwrap();
    std::fs::write(dir.join("places/Old Mill.md"), "# Old Mill\n\nQuiet.\n").unwrap();
    std::fs::write(dir.join("places/Town.md"), "# Town\n\n[[Old Mill]], [[places/Old Mill|the mill]], [[old mill#Loft]].\nOld Mill is far.\n").unwrap();
    std::fs::write(dir.join("places/map.svg"), "<svg><g id=\"Old Mill\"/></svg>").unwrap();
    let w = World::open(&dir).unwrap();
    let id = w.find("Old Mill").unwrap();
    assert!(w.plan_rename(id, "Town").is_err());
    assert!(w.plan_rename(id, "a/b").is_err());
    let plan = w.plan_rename(id, "New Mill").unwrap();
    assert!(dir.join("places/Old Mill.md").exists(), "a plan changes nothing");
    assert_eq!(plan.plain.len(), 1);
    plan.apply().unwrap();
    let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap();
    assert_eq!(read("places/New Mill.md"), "# New Mill\n\nQuiet.\n");
    assert_eq!(read("places/Town.md"), "# Town\n\n[[New Mill]], [[places/New Mill|the mill]], [[New Mill#Loft]].\nOld Mill is far.\n");
    assert!(read("places/map.svg").contains("id=\"New Mill\""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn map_pins() {
    let w = world();
    let map = w.map(w.find("Map of the Quern Hills").unwrap()).unwrap();
    let at = |name: &str| map.pins.iter().find(|p| p.0 == w.find(name).unwrap()).map(|p| (p.1, p.2)).unwrap();
    assert_eq!(map.pins.len(), 6);
    assert_eq!(at("Stonecap Mill"), (0.25, 0.36));
    assert!((at("The Tin Goose").0 - 0.615).abs() < 1e-6);
    assert!(w.map(w.find("Pell").unwrap()).is_none());
}

#[test]
fn a_link_to_a_section_of_the_same_note_is_fine() {
    let dir = std::env::temp_dir().join(format!("ned-section-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("A.md"), "# A\n\nSee [[#The end]] and [[B]].\n\n## The end\n").unwrap();
    std::fs::write(dir.join("B.md"), "# B\n\n[[A]]\n").unwrap();
    let w = World::open(&dir).unwrap();
    assert!(w.checks.is_empty(), "{:?}", w.checks);
    assert!(w.linked_markdown(w.find("A").unwrap()).contains("[The end](ned:0)"));
    std::fs::remove_dir_all(dir).unwrap();
}

fn view(alternate: Option<&str>, as_of: Option<&str>) -> World {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample-world");
    World::open_view(&root, &ned_core::View { alternate: alternate.map(Into::into), as_of: as_of.map(Into::into) }).unwrap()
}

#[test]
fn an_alternate_overrides_only_what_it_says() {
    let canon = world();
    let alt = view(Some("Quiet Bell"), None);
    assert_eq!(canon.alternates, ["Quiet Bell"]);
    assert_eq!(canon.notes.len(), alt.notes.len(), "overrides are not extra notes");
    let maud = alt.note(alt.find("Maud Quillon").unwrap());
    assert!(maud.text.contains("- Home: [[Pell]]") && !maud.text.contains("Tarn Abbey]]\n"));
    assert!(maud.text.contains("- Born: 17 Thaw 180"), "other facts stay");
    assert!(maud.text.contains("never took the bell"));
    assert_eq!(maud.tags, ["ally"]);
    assert!(maud.from_alternate.is_some());
    assert!(alt.set_tags(maud.id, &[]).is_err(), "an alternate view is read only");
}

#[test]
fn the_reader_view_shows_only_what_was_shown() {
    let one = view(None, Some("01"));
    assert!(one.find("02 The Weight of Brass").is_none());
    let tobin = one.note(one.find("Tobin Dray").unwrap());
    assert!(!tobin.text.contains("left the loft open") && !tobin.text.contains("courier"), "{}", tobin.text);
    let ilsabet = one.note(one.find("Ilsabet Dray").unwrap());
    assert!(ilsabet.text.contains("- Home: [[Stonecap Mill]]") && !ilsabet.text.contains("counts things"), "{}", ilsabet.text);
    assert!(one.find("Maud Quillon").is_none(), "she is not in chapter one");
    assert!(one.find("The Missing Bell").is_none(), "the plan is the author's");
    assert!(one.events.is_empty() && one.scenes.len() == 2 && one.checks.is_empty());

    let two = view(None, Some("02"));
    assert!(two.note(two.find("Tobin Dray").unwrap()).text.contains("left the loft open"));
    assert!(two.note(two.find("Maud Quillon").unwrap()).text.contains("Inspector of weights"));
}

#[test]
fn an_archived_alternate_comes_back() {
    use ned_core::git;
    let dir = std::env::temp_dir().join(format!("ned-archive-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("alts/Other Way")).unwrap();
    let run = |args: &[&str]| git::run(&dir, args).unwrap();
    run(&["init", "-q"]);
    run(&["config", "user.email", "test@example.invalid"]);
    run(&["config", "user.name", "test"]);
    std::fs::write(dir.join("alts/Other Way/A.md"), "# A\n").unwrap();
    assert!(git::archive_alternate(&dir, "alts", "Other Way").is_err(), "unsaved work stays");
    run(&["add", "-A"]);
    run(&["commit", "-qm", "alt"]);
    git::archive_alternate(&dir, "alts", "Other Way").unwrap();
    assert!(!dir.join("alts/Other Way").exists());
    assert_eq!(git::archived_alternates(&dir), ["other-way"]);
    run(&["commit", "-qam", "put away"]);
    git::restore_alternate(&dir, "alts", "Other Way").unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("alts/Other Way/A.md")).unwrap(), "# A\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_fact_table_is_read_as_facts() {
    let parsed = ned_core::md::parse("## At a glance\n\n| | |\n|---|---|\n| **Home** | [[Pell]] |\n| plain | row |\n");
    let facts: Vec<_> = parsed.fields.iter().map(|f| (f.key.as_str(), f.value.as_str())).collect();
    assert_eq!(facts, [("Home", "[[Pell]]")]);
}

#[test]
fn a_view_can_be_written_out() {
    let dir = std::env::temp_dir().join(format!("ned-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let w = view(None, Some("01"));
    w.export(&dir).unwrap();
    assert!(!dir.join("manuscript/02 The Weight of Brass.md").exists());
    let tobin = std::fs::read_to_string(dir.join("world/characters/Tobin Dray.md")).unwrap();
    assert!(!tobin.contains("courier"), "{tobin}");
    assert!(!dir.join("world/plans/The Missing Bell.md").exists());
    assert!(w.export(&dir).is_err(), "a folder with files is left alone");
    assert!(w.export(&w.root.join("out")).is_err(), "not inside the world");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn presence_plots_and_changes() {
    let w = world();
    let maud = w.find("Maud Quillon").unwrap();
    let gate = w.scenes.iter().find(|s| s.name == "East gate").unwrap();
    assert!(gate.unseen.contains(&maud) && !gate.people.contains(&maud));
    assert_eq!((gate.plots.len(), gate.stage.as_str()), (2, "revised"));
    let ilsabet = w.find("Ilsabet Dray").unwrap();
    assert_eq!(w.changes_of(ilsabet).len(), 1);

    let one = view(None, Some("01"));
    let plan = &one.note(one.find("Scene Plan").unwrap()).text;
    assert!(!plan.contains("Unseen") && !plan.contains("Maud") && plan.contains("East gate"), "{plan}");
    let home = |w: &World| {
        let note = w.note(w.find("Ilsabet Dray").unwrap());
        note.parsed.fields.iter().find(|f| f.key == "Home").map(|f| ned_core::md::plain(&f.value)).unwrap()
    };
    assert_eq!(home(&one), "Stonecap Mill");
    assert_eq!(home(&view(None, Some("02"))), "The Tin Goose");
}

fn write(root: &std::path::Path, file: &str, text: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn side_notes_a_time_grid_history_and_labelled_maps() {
    let root = std::env::temp_dir().join(format!("ned-grid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "codex/reference/Calendar.md", "# Calendar\n\n| Month | Everyday name | Season |\n|---|---|---|\n| First | Thaw | Spring |\n| Second | Reap | Autumn |\n");
    write(&root, "codex/characters/Ada.md", "# Ada\n\n| | |\n|---|---|\n| **Age** | 30; born Second Month 100 AS |\n\n| When | What happened |\n|---|---|\n| **Age 14** | Left home. |\n| **Childhood** | Undated. |\n| Reap 3 114 AS | Came to [[Pell]]. |\n");
    write(&root, "codex/places/Pell.md", "# Pell\n\n![map](map.svg)\n");
    write(&root, "codex/places/map.svg", "<svg width=\"100\" height=\"100\"><text x=\"50\" y=\"20\">Ford</text></svg>");
    write(&root, "codex/places/Times.md", "# Times\n\n| From \\ To | Pell | Upper Yard | Ford |\n|---|---|---|---|\n| **Pell** | — | 30 | 90 |\n| **Upper Yard** | 30 | — | 20 |\n| **Ford** | 90 | 20 | — |\n");
    write(&root, "non-canon/Ada — Non-Canon.md", "# Ada\n\nMay marry. See [[Pell]].\n");
    write(&root, "codex/Links.md", "[[Ada — Non-Canon]] [[Upper Yard]]\n");
    write(&root, "alts/stories/A story.md", "# A story\n");

    let world = ned_core::World::open(&root).unwrap();
    assert!(world.alternates.is_empty(), "a folder with no override is not an alternate");
    let ada = world.find("Ada").unwrap();
    assert_eq!(world.note(ada).companions.len(), 1);
    assert_eq!(world.find("Ada — Non-Canon"), Some(ada));
    assert!(!world.links_from(ada).iter().any(|e| world.note(e.to).title == "Pell" && world.note(ada).text.contains("May marry")));

    let (pell, ford, yard) = (world.find("Pell").unwrap(), world.find("Ford").unwrap(), world.find("Upper Yard").unwrap());
    assert!(world.note(yard).generated);
    // The time from the grid wins over a shorter chain through another place.
    let trip = ned_core::travel::fastest(&world, pell, ford, &[], None).unwrap();
    assert!((trip.hours - 1.5).abs() < 1e-9, "{}", trip.hours);

    let dates: Vec<&str> = world.events.iter().map(|e| e.date.as_str()).collect();
    assert_eq!(dates, ["114", "Reap 3 114 AS"]);
    let cal = ned_core::time::Calendar::of(&world);
    assert_eq!(cal.parse("Second Month 114 AS").unwrap().month, Some(1));
    assert_eq!(cal.parse("Thaw 1–3").unwrap().day, Some(1));
    assert!(cal.parse("Second year").is_none());
    assert_eq!(world.map(pell).unwrap().pins, vec![(ford, 0.5, 0.2)]);

    world.add_note(ada, "Check the date.").unwrap();
    let again = ned_core::World::open(&root).unwrap();
    assert_eq!(again.note(again.find("Ada").unwrap()).companions.len(), 2);
    again.plan_rename(again.find("Ada").unwrap(), "Ade").unwrap().apply().unwrap();
    let renamed = ned_core::World::open(&root).unwrap();
    assert_eq!(renamed.note(renamed.find("Ade").unwrap()).companions.len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn files_belong_to_the_note_that_their_folder_names() {
    let world = ned_core::World::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample-world")).unwrap();
    let owner = |file: &str| {
        let asset = world.assets.iter().find(|a| a.path.ends_with(file)).unwrap_or_else(|| panic!("no {file}"));
        (asset.media, asset.note.map(|id| world.note(id).title.as_str()))
    };
    assert_eq!(owner("portrait.png"), (ned_core::Media::Image, Some("Ilsabet Dray")));
    assert_eq!(owner("abbey-bell.mp3"), (ned_core::Media::Audio, Some("Tarn Abbey")));
    assert_eq!(owner("wheel.mp4"), (ned_core::Media::Video, Some("Stonecap Mill")));
    // A map belongs to the note that shows it.
    assert_eq!(owner("quern-hills.svg"), (ned_core::Media::Image, Some("Map of the Quern Hills")));
}

#[test]
fn a_yaml_header_gives_facts_links_and_tags() {
    let dir = std::env::temp_dir().join(format!("ned-yaml-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let note = "---\naliases:\n  - Old Ada\ntags: [Red, suspect]\nhome: \"[[Pell]]\"\nfriend: [[Pell]]\nage: 30\n---\n\n# Ada\n\nText.\n";
    std::fs::write(dir.join("Ada.md"), note).unwrap();
    std::fs::write(dir.join("Pell.md"), "# Pell\n\n[[Old Ada]]\n").unwrap();
    let w = World::open(&dir).unwrap();
    let ada = w.note(w.find("Old Ada").unwrap());
    assert_eq!(ada.title, "Ada");
    assert_eq!(ada.tags, ["red", "suspect"]);
    assert_eq!(ada.parsed.headings.len(), 1);
    assert!(ada.parsed.fields.iter().any(|f| f.key == "friend" && f.value == "[[Pell]]" && f.line == 6));
    assert_eq!(w.links_from(ada.id).len(), 1);
    let shown = w.linked_markdown(ada.id);
    assert!(shown.trim_start().starts_with("# Ada\n\n| Property | Value |"), "{shown}");
    assert!(shown.contains("| home | [Pell](ned:1) |") && !shown.contains("---\n\n#"), "{shown}");

    w.set_tags(ada.id, &["blue".to_string()]).unwrap();
    let text = std::fs::read_to_string(dir.join("Ada.md")).unwrap();
    assert_eq!(text, note.replace("tags: [Red, suspect]", "tags: [blue]"));
    assert_eq!(ned_core::with_tags("---\nage: 1\n---\nText.\n", &["a".to_string()]), "---\nage: 1\ntags: [a]\n---\nText.\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_custom_calendar_has_leap_days_eras_and_weeks() {
    use ned_core::time::Calendar;
    let dir = std::env::temp_dir().join(format!("ned-calendar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let table = "| Month | Days | Leap days | Every |\n|---|---|---|---|\n| First Frost | 20 | | |\n| Midnight | 1 | 1 | 4 |\n| Thaw | 40 | | |\n\n| Weekday |\n|---|\n| Oneday |\n| Twoday |\n\n| Era | First year |\n|---|---|\n| SA | 1001 |\n| before the fall | before |\n";
    std::fs::write(dir.join("Calendar.md"), table).unwrap();
    let cal = Calendar::of(&World::open(&dir).unwrap());
    let date = |t: &str| cal.parse(t).unwrap();
    assert_eq!(date("14th First Frost 3 SA"), date("First Frost 14, 1003"));
    assert_eq!(date("Twoday 2 Midnight 4").day, Some(2));
    assert_eq!(date("12 before the fall").year, -12);
    let days = |a: &str, b: &str| cal.ordinal(date(b)) - cal.ordinal(date(a));
    assert_eq!(days("1 First Frost 3", "1 First Frost 4"), 61);
    assert_eq!(days("1 First Frost 4", "1 First Frost 5"), 62);
    assert_eq!(cal.weekday(date("1 First Frost 1")), Some("Oneday"));
    assert_eq!(cal.weekday(date("2 First Frost 1")), Some("Twoday"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_note_from_a_template_has_its_kind() {
    use ned_core::templates;
    let dir = std::env::temp_dir().join(format!("ned-template-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("templates")).unwrap();
    std::fs::write(dir.join("templates/Ship.md"), "---\ntype: object\n---\n\n# {{name}}\n").unwrap();
    assert_eq!(templates::names(&dir), ["Ship"]);
    let path = templates::create(&dir, "Ship", "The Heron").unwrap();
    assert!(path.ends_with("objects/The Heron.md"));
    assert!(templates::create(&dir, "Ship", "The Heron").is_err());
    templates::create(&dir, "Character", "Ada").unwrap();
    let w = World::open(&dir).unwrap();
    assert_eq!(w.notes.len(), 2, "templates are not notes");
    assert_eq!(w.note(w.find("Ada").unwrap()).kind, ned_core::Kind::Person);
    for (_, body) in templates::STANDARD {
        assert!(body.contains("type: ") && body.contains("# {{name}}"));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn checkpoints_keep_and_restore_without_touching_the_branch() {
    use ned_core::git;
    let dir = std::env::temp_dir().join(format!("ned-checkpoint-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let run = |args: &[&str]| git::run(&dir, args).unwrap();
    run(&["init", "-q"]);
    run(&["config", "user.email", "test@example.invalid"]);
    run(&["config", "user.name", "test"]);
    let file = dir.join("A.md");
    std::fs::write(&file, "one\n").unwrap();
    assert!(git::quick_commit(&dir, "Checkpoint").unwrap());
    assert!(!git::quick_commit(&dir, "Checkpoint").unwrap(), "nothing changed");
    assert!(!git::snapshot(&dir).unwrap(), "the branch holds this state");

    std::fs::write(&file, "two\n").unwrap();
    std::fs::write(dir.join("B.md"), "new\n").unwrap();
    assert!(git::snapshot(&dir).unwrap());
    assert!(!git::snapshot(&dir).unwrap());
    assert_eq!(run(&["log", "--oneline"]).lines().count(), 1);
    assert!(run(&["diff", "--cached", "--name-only"]).is_empty(), "nothing is staged");

    std::fs::write(&file, "three\n").unwrap();
    let held = git::file_checkpoints(&dir, &file);
    assert_eq!(held.len(), 1);
    git::restore_file(&dir, &held[0].hash, &file).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");
    // The text before the restore is kept too.
    let held = git::file_checkpoints(&dir, &file);
    git::restore_file(&dir, &held[0].hash, &file).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "three\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn files_can_be_staged_stashed_and_pushed() {
    use ned_core::git;

    let base = std::env::temp_dir().join(format!("ned-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (dir, far) = (base.join("world"), base.join("far.git"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&far).unwrap();
    let run = |args: &[&str]| git::run(&dir, args).unwrap();
    git::run(&far, &["init", "-q", "--bare"]).unwrap();
    run(&["init", "-q"]);
    run(&["config", "user.name", "Test"]);
    run(&["config", "user.email", "test@example.com"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["remote", "add", "origin", &far.to_string_lossy()]);
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write("One [1].md", "one");
    write("Two.md", "two");

    git::stage(&dir, "One [1].md", true).unwrap();
    assert_eq!(git::status(&dir).unwrap().staged, ["One [1].md"]);
    git::stage(&dir, "One [1].md", false).unwrap();
    assert!(git::status(&dir).unwrap().staged.is_empty());
    git::stage(&dir, "One [1].md", true).unwrap();
    git::commit_staged(&dir, "one").unwrap();
    let status = git::status(&dir).unwrap();
    assert_eq!(status.changes, [("??".to_string(), "Two.md".to_string())]);
    assert_eq!(status.ahead, None);

    git::push(&dir).unwrap();
    assert_eq!(git::status(&dir).unwrap().ahead, Some(0));
    git::stash(&dir).unwrap();
    assert_eq!(git::status(&dir).unwrap().stashes, 1);
    assert!(!dir.join("Two.md").exists());
    git::stash_pop(&dir).unwrap();
    assert!(dir.join("Two.md").exists());
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_map_becomes_a_graph_that_keeps_north_up() {
    let world = World::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sample-world")).unwrap();
    let id = world.find("Map of the Quern Hills").unwrap();
    let map = world.map(id).unwrap();
    let graph = world.place_graph(&map);
    assert!(graph.places.len() >= map.pins.len().min(3));
    assert!(!graph.roads.is_empty());
    for &(id, x, y) in &map.pins {
        assert!(graph.places.iter().any(|p| *p == (id, x, y)) || map.pins.iter().filter(|p| p.0 == id).count() > 1, "a pin keeps its place");
    }
}

#[test]
fn a_week_can_start_again_each_year() {
    let dir = std::env::temp_dir().join(format!("ned-week-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Calendar.md"), "# Calendar\n\n| Month | Days |\n|---|---|\n| Frost | 30 |\n\n| Weekday | Starts again |\n|---|---|\n| One | each year |\n| Two | |\n| Three | |\n| Four | |\n| Five | |\n| Six | |\n| Seven | |\n").unwrap();
    let cal = ned_core::time::Calendar::of(&ned_core::World::open(&dir).unwrap());
    for year in [1, 2, 502] {
        let date = cal.parse(&format!("4 Frost {year}")).unwrap();
        assert_eq!(cal.weekday(date), Some("Four"), "year {year}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
