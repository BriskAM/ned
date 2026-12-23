//! Dates in an invented calendar, read from a `Month | Days` table.

use crate::World;

#[derive(Debug, Clone)]
pub struct Calendar {
    months: Vec<(String, u32)>,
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
                            months.push((name.clone(), n));
                        }
                    }
                }
            }
        }
        Calendar { months }
    }

    pub fn year_length(&self) -> u32 {
        let n: u32 = self.months.iter().map(|m| m.1).sum();
        if n == 0 { 365 } else { n }
    }

    /// Reads `187`, `Shear 212` or `14 Shear 212`.
    pub fn parse(&self, text: &str) -> Option<Date> {
        let parts: Vec<&str> = text.split_whitespace().collect();
        let month = |name: &str| self.months.iter().position(|m| m.0.eq_ignore_ascii_case(name));
        match parts.as_slice() {
            [y] => Some(Date { year: y.parse().ok()?, month: None, day: None }),
            [m, y] => Some(Date { year: y.parse().ok()?, month: Some(month(m)?), day: None }),
            [d, m, y] => Some(Date { year: y.parse().ok()?, month: Some(month(m)?), day: Some(d.parse().ok()?) }),
            _ => None,
        }
    }

    /// Days from the start of year 0. A vague date gives its first day.
    pub fn ordinal(&self, date: Date) -> i64 {
        let before: u32 = self.months.iter().take(date.month.unwrap_or(0)).map(|m| m.1).sum();
        date.year * i64::from(self.year_length()) + i64::from(before) + i64::from(date.day.unwrap_or(1)) - 1
    }

    /// The last day that a vague date can mean.
    pub fn last_ordinal(&self, date: Date) -> i64 {
        let span = match (date.month, date.day) {
            (_, Some(_)) => 1,
            (Some(m), None) => self.months.get(m).map_or(30, |m| m.1),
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
