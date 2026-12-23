//! Dates in an invented calendar, read from a `Month | Days` table.

use crate::World;

#[derive(Debug, Clone)]
pub struct Calendar {
    months: Vec<Month>,
}

#[derive(Debug, Clone)]
struct Month {
    name: String,
    /// The number word, such as `Third`.
    other: Option<String>,
    days: u32,
}

/// A date. A vague date has no month or no day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i64,
    pub month: Option<usize>,
    pub day: Option<u32>,
}

impl Calendar {
    pub fn of(world: &World) -> Calendar {
        let mut months = Vec::new();
        for note in &world.notes {
            for table in &note.parsed.tables {
                if let Some([month, days]) = table.columns(["Month", "Days"]) {
                    for (_, row) in &table.rows {
                        if let (Some(name), Some(n)) = (row.get(month), row.get(days).and_then(|d| d.parse().ok())) {
                            months.push(Month { name: name.clone(), other: None, days: n });
                        }
                    }
                } else if let Some([month, everyday, _]) = table.columns(["Month", "Everyday name", "Season"]) {
                    // `Third | Blossom`: also written `Third Month`. Each has 30 days.
                    for (_, row) in &table.rows {
                        if let (Some(number), Some(name)) = (row.get(month), row.get(everyday)) {
                            months.push(Month { name: name.clone(), other: Some(number.clone()), days: 30 });
                        }
                    }
                }
            }
        }
        Calendar { months }
    }

    pub fn year_length(&self) -> u32 {
        let n: u32 = self.months.iter().map(|m| m.days).sum();
        if n == 0 { 365 } else { n }
    }

    /// Reads `187`, `Shear 212`, `14 Shear 212`, `Shear 14`, `Third Month 456 AS`
    /// and a span such as `Shear 1–3` (its first day). A day with no year comes
    /// every year, and has year 0. Text in brackets is not read.
    pub fn parse(&self, text: &str) -> Option<Date> {
        let text = text.split('(').next().unwrap_or(text).replace(['*', '`', ',', ';'], " ");
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut date = Date { year: 0, month: None, day: None };
        let mut year = None;
        let mut i = 0;
        while i < words.len() {
            let word = words[i];
            let numbered = words.get(i + 1).is_some_and(|w| w.eq_ignore_ascii_case("Month"));
            let month = self.months.iter().position(|m| m.name.eq_ignore_ascii_case(word) || (numbered && m.other.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(word))));
            let number = word.split(['–', '-']).next().and_then(|n| n.parse::<i64>().ok());
            if let Some(m) = month {
                if date.month.is_none() {
                    date.month = Some(m);
                }
                if numbered {
                    i += 1;
                }
            } else if word.eq_ignore_ascii_case("BS") {
                year = year.map(|y: i64| -y);
            } else if let Some(n) = number {
                let near_month = date.month.is_some() || words.get(i + 1).is_some_and(|w| self.months.iter().any(|m| m.name.eq_ignore_ascii_case(w)));
                if near_month && n <= 31 && date.day.is_none() {
                    date.day = Some(n as u32);
                } else if year.is_none() {
                    year = Some(n);
                }
            } else if !["AS", "of", "to", "and"].iter().any(|s| s.eq_ignore_ascii_case(word)) {
                // Other words mean that this is not a date.
                return None;
            }
            i += 1;
        }
        date.year = year.unwrap_or(0);
        (year.is_some() || date.day.is_some()).then_some(date)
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
        let before: u32 = self.months.iter().take(date.month.unwrap_or(0)).map(|m| m.days).sum();
        date.year * i64::from(self.year_length()) + i64::from(before) + i64::from(date.day.unwrap_or(1)) - 1
    }

    /// The last day that a vague date can mean.
    pub fn last_ordinal(&self, date: Date) -> i64 {
        let span = match (date.month, date.day) {
            (_, Some(_)) => 1,
            (Some(m), None) => self.months.get(m).map_or(30, |m| m.days),
            (None, None) => self.year_length(),
        };
        self.ordinal(date) + i64::from(span) - 1
    }
}

/// `06:00` as hours after midnight.
pub fn clock(text: &str) -> Option<f64> {
    let (h, m) = text.trim().split_once(':')?;
    Some(h.parse::<f64>().ok()? + m.parse::<f64>().ok()? / 60.0)
}
