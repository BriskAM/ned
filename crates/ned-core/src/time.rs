//! Dates in an invented calendar. Everything comes from tables in the world:
//!
//! | Table | Meaning |
//! |---|---|
//! | `Month, Days` | The months in order. A festival of one day is a month of one day |
//! | ... with `Leap days, Every` | Extra days in every year that `Every` divides |
//! | `Month, Everyday name, Season` | Months of 30 days with a number word |
//! | `Weekday` | The days of the week in order. The first is 1 of month 1, year 1 |
//! | `Era, First year` | `before` counts back; a number is the year that the era calls 1 |

use crate::World;

#[derive(Debug, Clone)]
pub struct Calendar {
    months: Vec<Month>,
    weekdays: Vec<String>,
    /// The week starts again on the first day of each year.
    restarts: bool,
    eras: Vec<Era>,
}

#[derive(Debug, Clone)]
struct Month {
    name: String,
    /// The number word, such as `Third`.
    other: Option<String>,
    days: u32,
    /// Extra days, in each year that the number divides.
    leap: Option<(u32, i64)>,
}

#[derive(Debug, Clone)]
struct Era {
    name: String,
    /// The year that this era calls 1. `None` counts back from year 0.
    first: Option<i64>,
}

/// A date. A vague date has no month or no day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i64,
    pub month: Option<usize>,
    pub day: Option<u32>,
}

/// How many words at `at` spell `name`, which can have spaces.
fn spells(words: &[&str], at: usize, name: &str) -> Option<usize> {
    let mut count = 0;
    for part in name.split_whitespace() {
        if !words.get(at + count)?.eq_ignore_ascii_case(part) {
            return None;
        }
        count += 1;
    }
    (count > 0).then_some(count)
}

/// `14`, `14th` and the first day of `1–3`.
fn number(word: &str) -> Option<i64> {
    let first = word.split(['–', '-']).next()?;
    let digits = ["st", "nd", "rd", "th"].iter().find_map(|end| first.strip_suffix(end)).unwrap_or(first);
    digits.parse().ok()
}

impl Calendar {
    pub fn of(world: &World) -> Calendar {
        let mut cal = Calendar { months: Vec::new(), weekdays: Vec::new(), restarts: false, eras: Vec::new() };
        for note in &world.notes {
            for table in &note.parsed.tables {
                let cell = |row: &[String], i: usize| row.get(i).map_or("", |c| c.trim()).to_string();
                if let Some([month, days]) = table.columns(["Month", "Days"]) {
                    let leap = table.columns(["Leap days", "Every"]);
                    for (_, row) in &table.rows {
                        if let Ok(n) = cell(row, days).parse() {
                            let leap = leap.and_then(|[extra, every]| Some((cell(row, extra).parse().ok()?, cell(row, every).parse().ok().filter(|&e| e > 0)?)));
                            cal.months.push(Month { name: cell(row, month), other: None, days: n, leap });
                        }
                    }
                } else if let Some([month, everyday, _]) = table.columns(["Month", "Everyday name", "Season"]) {
                    // `Third | Blossom`: also written `Third Month`. Each has 30 days.
                    for (_, row) in &table.rows {
                        cal.months.push(Month { name: cell(row, everyday), other: Some(cell(row, month)), days: 30, leap: None });
                    }
                }
                if let Some(day) = table.column("Weekday") {
                    if let Some(again) = table.column("Starts again") {
                        cal.restarts |= table.rows.iter().any(|(_, row)| cell(row, again).eq_ignore_ascii_case("each year"));
                    }
                    cal.weekdays.extend(table.rows.iter().map(|(_, row)| cell(row, day)).filter(|d| !d.is_empty()));
                }
                if let Some([era, first]) = table.columns(["Era", "First year"]) {
                    for (_, row) in &table.rows {
                        cal.eras.push(Era { name: cell(row, era), first: cell(row, first).parse().ok() });
                    }
                }
            }
        }
        if cal.eras.is_empty() {
            cal.eras = vec![Era { name: "AS".into(), first: Some(1) }, Era { name: "BS".into(), first: None }];
        }
        cal
    }

    pub fn year_length(&self) -> u32 {
        let n: u32 = self.months.iter().map(|m| m.days).sum();
        if n == 0 { 365 } else { n }
    }

    fn month_length(&self, month: usize, year: i64) -> u32 {
        self.months.get(month).map_or(30, |m| m.days + m.leap.filter(|l| year.rem_euclid(l.1) == 0).map_or(0, |l| l.0))
    }

    /// Reads `187`, `Shear 212`, `14 Shear 212`, `Shear 14th`, `Third Month
    /// 456 AS` and a span such as `Shear 1–3` (its first day). A day with no
    /// year comes every year, and has year 0. Text in brackets is not read.
    pub fn parse(&self, text: &str) -> Option<Date> {
        let text = text.split('(').next().unwrap_or(text).replace(['*', '`', ',', ';'], " ");
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut date = Date { year: 0, month: None, day: None };
        let mut year = None;
        // The longest month name that starts here.
        let month_at = |i: usize| {
            self.months
                .iter()
                .enumerate()
                .filter_map(|(m, month)| {
                    let numbered = month.other.as_deref().filter(|o| words.get(i).is_some_and(|w| w.eq_ignore_ascii_case(o)) && words.get(i + 1).is_some_and(|w| w.eq_ignore_ascii_case("Month")));
                    numbered.map(|_| (m, 2)).or_else(|| spells(&words, i, &month.name).map(|n| (m, n)))
                })
                .max_by_key(|found| found.1)
        };
        let mut i = 0;
        while i < words.len() {
            let word = words[i];
            if let Some((m, used)) = month_at(i) {
                date.month.get_or_insert(m);
                i += used;
                continue;
            }
            if let Some((era, used)) = self.eras.iter().find_map(|e| spells(&words, i, &e.name).map(|n| (e, n))) {
                year = year.map(|y: i64| match era.first {
                    Some(first) => first + y - 1,
                    None => -y,
                });
                i += used;
                continue;
            }
            if let Some(used) = self.weekdays.iter().find_map(|d| spells(&words, i, d)) {
                i += used;
                continue;
            }
            if let Some(n) = number(word) {
                let near_month = date.month.is_some() || month_at(i + 1).is_some();
                let longest = date.month.or_else(|| month_at(i + 1).map(|f| f.0)).map_or(31, |m| i64::from(self.months[m].days + self.months[m].leap.map_or(0, |l| l.0)));
                if near_month && n <= longest && date.day.is_none() {
                    date.day = Some(n as u32);
                } else if year.is_none() {
                    year = Some(n);
                }
            } else if !["of", "to", "and", "the"].iter().any(|s| s.eq_ignore_ascii_case(word)) {
                // Other words mean that this is not a date.
                return None;
            }
            i += 1;
        }
        date.year = year.unwrap_or(0);
        (year.is_some() || date.day.is_some()).then_some(date)
    }

    /// The day of the week of a full date, if the world has weekdays.
    pub fn weekday(&self, date: Date) -> Option<&str> {
        if self.weekdays.is_empty() || date.day.is_none() || date.month.is_none() || date.year == 0 {
            return None;
        }
        let start = if self.restarts { date.year } else { 1 };
        let since = self.ordinal(date) - self.ordinal(Date { year: start, month: Some(0), day: Some(1) });
        Some(&self.weekdays[since.rem_euclid(self.weekdays.len() as i64) as usize])
    }

    /// Where a date sorts. A day that comes every year sorts after the rest.
    pub fn order(&self, text: &str) -> i64 {
        match self.parse(text) {
            Some(d) if d.year == 0 => i64::MAX / 2 + self.ordinal(d),
            Some(d) => self.ordinal(d),
            None => i64::MIN,
        }
    }

    /// Days from the start of year 0. A vague date gives its first day.
    pub fn ordinal(&self, date: Date) -> i64 {
        let before: u32 = (0..date.month.unwrap_or(0)).map(|m| self.month_length(m, date.year)).sum();
        // The leap days of the years from 0 to this one.
        let leaps: i64 = self.months.iter().filter_map(|m| m.leap).map(|(extra, every)| i64::from(extra) * -(-date.year).div_euclid(every)).sum();
        date.year * i64::from(self.year_length()) + leaps + i64::from(before) + i64::from(date.day.unwrap_or(1)) - 1
    }

    /// The last day that a vague date can mean.
    pub fn last_ordinal(&self, date: Date) -> i64 {
        match (date.month, date.day) {
            (_, Some(_)) => self.ordinal(date),
            (Some(m), None) => self.ordinal(date) + i64::from(self.month_length(m, date.year)) - 1,
            (None, None) => self.ordinal(Date { year: date.year + 1, ..date }) - 1,
        }
    }
}

/// `06:00` as hours after midnight.
pub fn clock(text: &str) -> Option<f64> {
    let (h, m) = text.trim().split_once(':')?;
    Some(h.parse::<f64>().ok()? + m.parse::<f64>().ok()? / 60.0)
}
