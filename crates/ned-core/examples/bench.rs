//! Writes a large invented world to a temporary folder and times the core.
//! Run: cargo run --release -p ned-core --example bench

use ned_core::{World, travel};
use std::fmt::Write as _;
use std::time::Instant;

fn main() -> std::io::Result<()> {
    let root = std::env::temp_dir().join("ned-bench-world");
    let _ = std::fs::remove_dir_all(&root);
    for dir in ["world/characters", "world/places", "manuscript", "world/reference"] {
        std::fs::create_dir_all(root.join(dir))?;
    }
    let (people, places, chapters) = (1500, 500, 80);
    for i in 0..people {
        let text = format!("# Person{i} Test\n\n- Home: [[Place{}]]\n- Friend: [[Person{} Test]]\n\nA short note about this person.\n", i % places, (i + 1) % people);
        std::fs::write(root.join(format!("world/characters/Person{i} Test.md")), text)?;
    }
    let mut routes = String::from("| From | To | Distance | Way | Closed |\n|---|---|---|---|---|\n");
    for i in 0..places {
        std::fs::write(root.join(format!("world/places/Place{i}.md")), format!("# Place{i}\n\nA place.\n"))?;
        writeln!(routes, "| [[Place{i}]] | [[Place{}]] | {} | road | |", (i + 1) % places, 3 + i % 20).unwrap();
        writeln!(routes, "| [[Place{i}]] | [[Place{}]] | {} | road | |", (i * 7 + 3) % places, 9 + i % 30).unwrap();
    }
    routes.push_str("\n| Mode | Speed (km/h) | Hours per day | Ways |\n|---|---|---|---|\n| Walk | 4 | 8 | road |\n| Horse | 8 | 6 | road |\n");
    std::fs::write(root.join("world/reference/Routes.md"), routes)?;
    for c in 0..chapters {
        let mut text = format!("# Chapter {c}\n\n");
        for i in 0..700 {
            let n = (c * 31 + i) % people;
            writeln!(text, "Person{n} walked to Place{} and thought for a while about the weather there.{}", i % places, if i % 5 == 4 { "\n" } else { "" }).unwrap();
        }
        std::fs::write(root.join(format!("manuscript/{c:03}.md")), text)?;
    }

    let time = |what: &str, run: &mut dyn FnMut()| {
        let start = Instant::now();
        run();
        println!("{what:<28} {:>8.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    };
    let mut world = None;
    time("open the world", &mut || world = World::open(&root).ok());
    let w = world.expect("the world opens");
    let words: usize = w.notes.iter().map(|n| n.text.split_whitespace().count()).sum();
    println!("{} notes, {words} words", w.notes.len());
    let id = w.find("Person3 Test").unwrap();
    let chapter = w.find("000").unwrap();
    time("links of one person", &mut || drop(w.neighbors(id)));
    time("links of one chapter", &mut || drop(w.neighbors(chapter)));
    time("linked text of a chapter", &mut || drop(w.linked_markdown(chapter)));
    time("chapters that name a person", &mut || { std::hint::black_box(w.seen_in(id)); });
        let (a, b) = (w.find("Place0").unwrap(), w.find("Place250").unwrap());
    time("one trip", &mut || drop(travel::fastest(&w, a, b, &[], None)));
    if std::env::args().any(|a| a == "keep") { println!("{}", root.display()); return Ok(()); }
    std::fs::remove_dir_all(&root)
}
