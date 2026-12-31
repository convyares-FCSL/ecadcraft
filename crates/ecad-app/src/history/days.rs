//! The day a step was made, as the person at this computer has it: their clock and their time zone, and the words of a day
//! and a month in the language shown. The file keeps the moment; nothing here is stored.

use std::sync::Arc;

use chrono::{Datelike, NaiveDate};
use ecad_file::history::{clock_in, day_in, full_time_in, short_time_in};
use ecad_text_macros::tr;

use crate::history::lines::{Day, Month};

/// The clock and the time zone History goes by.
#[derive(Clone)]
pub struct Clock {
    /// Now, in milliseconds since 1970.
    pub now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
    /// The zone's offset from UTC at a moment, in seconds; `None` when it is not known, and times are UTC and say so.
    pub offset: Arc<dyn Fn(u64) -> Option<i64> + Send + Sync>,
}

impl Default for Clock {
    /// The clock and the zone of this computer.
    fn default() -> Self {
        Clock { now_ms: Arc::new(|| (crate::shell::host::host().now_ms)()), offset: Arc::new(ecad_engine::history::local_offset) }
    }
}

impl std::fmt::Debug for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(std::any::type_name::<Self>()).finish_non_exhaustive()
    }
}

impl Clock {
    /// The day `ms` is on.
    pub fn day(&self, ms: u64) -> NaiveDate {
        day_in(ms, (self.offset)(ms))
    }

    pub fn today(&self) -> NaiveDate {
        self.day((self.now_ms)())
    }

    /// `MM-DD HH:MM` this year, `YYYY-MM-DD` otherwise.
    pub fn short(&self, ms: Option<u64>) -> String {
        short_time_in(ms, Some((self.now_ms)()), ms.and_then(|ms| (self.offset)(ms)))
    }

    /// `YYYY-MM-DD HH:MM`.
    pub fn full(&self, ms: Option<u64>) -> String {
        full_time_in(ms, ms.and_then(|ms| (self.offset)(ms)))
    }

    /// The time of a step under the heading of `day`: the time alone, with its date when it was made on another day.
    pub fn under(&self, ms: Option<u64>, day: Day) -> String {
        match ms.filter(|ms| Some(self.day(*ms)) == day) {
            Some(ms) => clock_in(ms, (self.offset)(ms)),
            None => self.short(ms),
        }
    }
}

/// The words of `day`'s heading: **Today**, **Yesterday**, or the date.
pub(crate) fn day_words(day: Day, today: NaiveDate) -> String {
    let Some(d) = day else { return tr!("history.day.no_date").to_string() };
    match (today - d).num_days() {
        0 => tr!("history.release_dialog.today").to_string(),
        1 => tr!("history.day.yesterday").to_string(),
        _ => date_words(d),
    }
}

/// A date with the name of its month: `12 March 2031`.
pub(crate) fn date_words(d: NaiveDate) -> String {
    if d.day() == 1 {
        tr!("history.day.first_of_month", month = month_name(d.month()).to_string(), year = d.year().to_string())
    } else {
        tr!("history.day.date", day = d.day().to_string(), month = month_name(d.month()).to_string(), year = d.year().to_string())
    }
}

/// The words of a month's heading.
pub(crate) fn month_words((year, month): Month) -> String {
    let words = tr!("history.day.month", month = month_name(month).to_string(), year = year.to_string());
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => tr!("history.month.january"),
        2 => tr!("history.month.february"),
        3 => tr!("history.month.march"),
        4 => tr!("history.month.april"),
        5 => tr!("history.month.may"),
        6 => tr!("history.month.june"),
        7 => tr!("history.month.july"),
        8 => tr!("history.month.august"),
        9 => tr!("history.month.september"),
        10 => tr!("history.month.october"),
        11 => tr!("history.month.november"),
        _ => tr!("history.month.december"),
    }
}
