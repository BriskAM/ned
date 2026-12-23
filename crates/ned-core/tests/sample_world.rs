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
