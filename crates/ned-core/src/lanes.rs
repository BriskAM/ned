//! Lays rows out on lanes, like a git graph: one dot for each row, and the
//! lines that pass through it.

/// The top, middle and bottom of a row.
pub const TOP: u8 = 0;
pub const MID: u8 = 1;
pub const END: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub from: (usize, u8),
    pub to: (usize, u8),
    /// The lane that gives the line its colour.
    pub colour: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    /// Where the dot is.
    pub lane: usize,
    pub lines: Vec<Line>,
}

fn line(from: usize, at: u8, to: usize, until: u8, colour: usize) -> Line {
    Line { from: (from, at), to: (to, until), colour }
}

fn free<T>(lanes: &mut Vec<Option<T>>, first: usize) -> usize {
    match (first..lanes.len()).find(|&i| lanes[i].is_none()) {
        Some(i) => i,
        None => {
            lanes.resize_with(lanes.len().max(first) + 1, || None);
            lanes.len() - 1
        }
    }
}

/// Commits, newest first, each with its parents.
pub fn commits(commits: &[(&str, Vec<&str>)]) -> Vec<Row> {
    // What each lane is waiting for.
    let mut waiting: Vec<Option<&str>> = Vec::new();
    let mut rows = Vec::new();
    for (hash, parents) in commits {
        let lane = match waiting.iter().position(|w| *w == Some(*hash)) {
            Some(i) => i,
            None => free(&mut waiting, 0),
        };
        let mut lines = Vec::new();
        for (i, wait) in waiting.iter_mut().enumerate() {
            match wait {
                Some(w) if *w == *hash => {
                    lines.push(line(i, TOP, lane, MID, i));
                    *wait = None;
                }
                Some(_) => lines.push(line(i, TOP, i, END, i)),
                None => {}
            }
        }
        for (n, parent) in parents.iter().enumerate() {
            let mut found = waiting.iter().position(|w| *w == Some(*parent));
            // The first parent stays on the left. A lane further right that
            // waits for it bends over to this one.
            if let Some(i) = found.filter(|&i| n == 0 && i > lane) {
                waiting[i] = None;
                if let Some(through) = lines.iter_mut().find(|l| **l == line(i, TOP, i, END, i)) {
                    through.to = (lane, END);
                }
                found = None;
            }
            let target = match found {
                Some(i) => i,
                None if n == 0 => {
                    if waiting.len() <= lane {
                        waiting.resize(lane + 1, None);
                    }
                    lane
                }
                None => free(&mut waiting, 0),
            };
            waiting[target] = Some(*parent);
            lines.push(line(lane, MID, target, END, if n == 0 { lane } else { target }));
        }
        rows.push(Row { lane, lines });
    }
    rows
}

/// Rows in time order, each in a thread or not. A thread leaves the main lane
/// at its first row and joins it again after its last.
pub fn threads(rows: &[Option<usize>]) -> Vec<Row> {
    let mut lanes: Vec<Option<usize>> = Vec::new();
    let mut out = Vec::new();
    for (i, &thread) in rows.iter().enumerate() {
        let main_from = if i == 0 { MID } else { TOP };
        let main_to = if i + 1 == rows.len() { MID } else { END };
        let mut lines = Vec::new();
        if main_from != main_to {
            lines.push(line(0, main_from, 0, main_to, 0));
        }
        for (l, held) in lanes.iter().enumerate() {
            if held.is_some() && *held != thread {
                lines.push(line(l, TOP, l, END, l));
            }
        }
        let mut lane = 0;
        if let Some(thread) = thread {
            let first = !rows[..i].contains(&Some(thread));
            let last = !rows[i + 1..].contains(&Some(thread));
            lane = match lanes.iter().position(|h| *h == Some(thread)) {
                Some(l) => l,
                None => free(&mut lanes, 1),
            };
            lanes[lane] = Some(thread);
            lines.push(if first { line(0, TOP, lane, MID, lane) } else { line(lane, TOP, lane, MID, lane) });
            lines.push(if last { line(lane, MID, 0, END, lane) } else { line(lane, MID, lane, END, lane) });
            if last {
                lanes[lane] = None;
            }
        }
        out.push(Row { lane, lines });
    }
    out
}

/// The number of lanes that the rows use.
pub fn width(rows: &[Row]) -> usize {
    rows.iter().flat_map(|r| r.lines.iter().flat_map(|l| [l.from.0, l.to.0]).chain([r.lane])).max().map_or(1, |m| m + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_merge_takes_a_second_lane_and_gives_it_back() {
        let rows = commits(&[("m", vec!["a", "b"]), ("b", vec!["r"]), ("a", vec!["r"]), ("r", vec![])]);
        assert_eq!(rows.iter().map(|r| r.lane).collect::<Vec<_>>(), [0, 1, 0, 0]);
        assert!(rows[0].lines.contains(&line(0, MID, 1, END, 1)));
        assert!(rows[2].lines.contains(&line(1, TOP, 0, END, 1)));
        assert_eq!(width(&rows), 2);
    }

    #[test]
    fn a_thread_leaves_the_main_lane_and_comes_back() {
        let rows = threads(&[None, Some(7), Some(8), Some(7), None]);
        assert_eq!(rows.iter().map(|r| r.lane).collect::<Vec<_>>(), [0, 1, 2, 1, 0]);
        assert!(rows[1].lines.contains(&line(0, TOP, 1, MID, 1)));
        assert!(rows[2].lines.contains(&line(2, MID, 0, END, 2)));
        assert!(rows[3].lines.contains(&line(1, MID, 0, END, 1)));
    }
}
