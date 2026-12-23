//! Rows of tabs: how they move about, and how they are kept between runs.

/// Takes a tab out of a row. The one before it is shown next.
pub fn take<T>(tabs: &mut Vec<T>, active: &mut usize, index: usize) -> Option<T> {
    if index >= tabs.len() {
        return None;
    }
    if *active >= index && *active > 0 {
        *active -= 1;
    }
    Some(tabs.remove(index))
}

/// Puts a tab at a place in a row, or at its end, and shows it. A tab that the
/// row has already moves there, so there are never two of one.
pub fn put<T: PartialEq>(tabs: &mut Vec<T>, active: &mut usize, at: Option<usize>, tab: T) {
    if let Some(old) = tabs.iter().position(|t| *t == tab) {
        tabs.remove(old);
    }
    let at = at.unwrap_or(tabs.len()).min(tabs.len());
    tabs.insert(at, tab);
    *active = at;
}

/// Where a kept tab was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Pane(usize),
    Dock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub place: Place,
    pub active: bool,
    /// One letter for what the tab shows.
    pub kind: char,
    /// A path inside the world, or the name of a tool.
    pub name: String,
}

/// What was open when ned was last used in one world.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Session {
    /// The panes are above each other.
    pub down: bool,
    /// Whether the left, right and bottom panels were shown.
    pub panels: Option<[bool; 3]>,
    /// The bottom row was kept. It can be empty.
    pub dock: bool,
    pub tabs: Vec<Saved>,
}

impl Session {
    pub fn text(&self) -> String {
        let mut out = String::new();
        if self.down {
            out.push_str("down\n");
        }
        if let Some(panels) = self.panels {
            let marks: String = panels.map(|on| if on { '1' } else { '0' }).iter().collect();
            out.push_str(&format!("panels\t{marks}\n"));
        }
        if self.dock {
            out.push_str("dock\n");
        }
        for tab in &self.tabs {
            let place = match tab.place {
                Place::Pane(i) => i.to_string(),
                Place::Dock => "d".into(),
            };
            out.push_str(&format!("{place}\t{}\t{}\t{}\n", u8::from(tab.active), tab.kind, tab.name));
        }
        out
    }

    /// Reads kept text. Lines that it does not know are left out.
    pub fn parse(text: &str) -> Session {
        let mut out = Session::default();
        for line in text.lines() {
            let parts: Vec<&str> = line.splitn(4, '\t').collect();
            match parts[..] {
                ["down"] => out.down = true,
                ["dock"] => out.dock = true,
                ["panels", marks] if marks.len() == 3 => {
                    let mut on = marks.chars().map(|c| c == '1');
                    out.panels = Some(std::array::from_fn(|_| on.next().unwrap_or(true)));
                }
                [place, active, kind, name] => {
                    let place = if place == "d" {
                        Place::Dock
                    } else {
                        match place.parse() {
                            Ok(i) if i < 2 => Place::Pane(i),
                            _ => continue,
                        }
                    };
                    let Some(kind) = kind.chars().next() else { continue };
                    out.tabs.push(Saved { place, active: active == "1", kind, name: name.into() });
                }
                _ => {}
            }
        }
        out
    }
}

/// The program that runs in the shell of a terminal that `me` started, from the
/// output of `ps -axo pid=,ppid=,comm=`. A shell that waits is not a program.
pub fn running(ps: &str, me: u32) -> Option<String> {
    let rows: Vec<(u32, u32, &str)> = ps
        .lines()
        .filter_map(|line| {
            let (pid, rest) = line.trim_start().split_once(' ')?;
            let (parent, name) = rest.trim_start().split_once(' ')?;
            Some((pid.parse().ok()?, parent.parse().ok()?, name.trim()))
        })
        .collect();
    let under = |parent: u32| rows.iter().filter(move |r| r.1 == parent);
    for login in under(me).filter(|r| r.2.ends_with("login")) {
        for shell in under(login.0) {
            if let Some(program) = under(shell.0).next() {
                return Some(program.2.rsplit('/').next().unwrap_or(program.2).to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_takes_the_place_it_is_dropped_on() {
        // To the right, to the left, and to the end.
        for (from, at, want) in [(0, Some(2), "bcad"), (3, Some(1), "adbc"), (1, None, "acdb")] {
            let mut tabs: Vec<char> = "abcd".chars().collect();
            let mut active = 0;
            let tab = take(&mut tabs, &mut active, from).unwrap();
            put(&mut tabs, &mut active, at, tab);
            assert_eq!(tabs.iter().collect::<String>(), want);
            assert_eq!(tabs[active], tab);
        }
    }

    #[test]
    fn a_row_never_has_one_tab_twice() {
        let mut tabs = vec!['a', 'b', 'c'];
        let mut active = 0;
        put(&mut tabs, &mut active, Some(9), 'a');
        assert_eq!(tabs, ['b', 'c', 'a']);
        assert_eq!(active, 2);
        assert_eq!(take(&mut tabs, &mut active, 7), None);
    }

    #[test]
    fn closing_keeps_the_open_tab() {
        let mut tabs = vec!['a', 'b', 'c'];
        let mut active = 2;
        take(&mut tabs, &mut active, 0);
        assert_eq!(tabs[active], 'c');
        take(&mut tabs, &mut active, 1);
        assert_eq!(tabs[active], 'b');
        take(&mut tabs, &mut active, 0);
        assert_eq!((tabs.len(), active), (0, 0));
    }

    #[test]
    fn a_session_comes_back() {
        let tab = |place, active, kind, name: &str| Saved { place, active, kind, name: name.into() };
        let session = Session {
            down: true,
            panels: Some([true, false, true]),
            dock: true,
            tabs: vec![tab(Place::Pane(1), true, 'n', "a b/c.md"), tab(Place::Dock, false, 't', "terminal"), tab(Place::Dock, true, 'n', "x.md")],
        };
        assert_eq!(Session::parse(&session.text()), session);
        // The lines of an older ned, and one that nobody knows.
        let old = Session::parse("0\t1\tn\ta.md\n7\t1\tn\tb.md\nwhat\n");
        assert_eq!(old, Session { tabs: vec![tab(Place::Pane(0), true, 'n', "a.md")], ..Default::default() });
    }

    #[test]
    fn a_waiting_shell_is_not_a_program() {
        let idle = "  1 0 /sbin/launchd\n 50 1 /ned\n 60 50 /usr/bin/login\n 61 60 -/bin/zsh\n 70 50 git\n";
        assert_eq!(running(idle, 50), None);
        assert_eq!(running(&format!("{idle} 80 61 /usr/bin/vim\n"), 50), Some("vim".into()));
        assert_eq!(running(&format!("{idle} 80 61 /usr/bin/vim\n"), 51), None);
    }
}
