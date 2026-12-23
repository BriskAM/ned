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
