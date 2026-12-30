//! What Home shows of the projects on its list without opening one: a small picture of the page each was left on
//! ([`pictures`]), and a look at each file from outside ([`looks`]). Both work on threads of their own, so an absent drive
//! holds neither the window nor a project being opened. [`rename`] gives a project that is not open another name.

pub mod looks;
pub mod pictures;
pub mod rename;

/// When a project was last worked on, in local time: the day in words where it is near.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    /// `16:05`
    Today(String),
    Yesterday(String),
    /// `24-Dec-2026 16:05`
    On(String),
}

/// The time `ms` as it is said at `now_ms`; `None` when there is none.
#[must_use]
pub fn when(ms: u64, now_ms: u64) -> Option<When> {
    let offset = crate::history::local_offset;
    when_in((ms, offset(ms)?), (now_ms, offset(now_ms)?))
}

/// [`when`], each time with its zone's offset from UTC in seconds.
fn when_in(ms: (u64, i64), now: (u64, i64)) -> Option<When> {
    let local = |(ms, offset): (u64, i64)| chrono::DateTime::from_timestamp(i64::try_from(ms / 1000).ok()? + offset, 0).map(|t| t.naive_utc());
    let (at, now) = (Some(ms).filter(|m| m.0 > 0).and_then(local)?, local(now)?);
    let time = at.format("%H:%M").to_string();
    Some(match (now.date() - at.date()).num_days() {
        0 => When::Today(time),
        1 => When::Yesterday(time),
        _ => When::On(at.format("%d-%b-%Y %H:%M").to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_is_said_in_words_where_it_is_near_and_in_local_time() {
        const HOUR: u64 = 3_600_000;
        // 27 December 2026, 08:10 UTC.
        let now = 1_798_359_000_000;
        let said = |back: u64, offset: i64| when_in((now - back, offset), (now, offset));
        for (back, offset, want) in [
            (HOUR, 0, When::Today("07:10".into())),
            (9 * HOUR, 0, When::Yesterday("23:10".into())),
            // The same moment is still today an hour further east.
            (9 * HOUR, 3600, When::Today("00:10".into())),
            (33 * HOUR, 0, When::On("25-Dec-2026 23:10".into())),
        ] {
            assert_eq!(said(back, offset), Some(want));
        }
        assert_eq!(when_in((0, 0), (now, 0)), None, "never");
    }
}
