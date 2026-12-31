//! The time the graph shows: how long it is, and where its right edge stands.
//!
//! # Semantics
//! - A person picks how long it is from a list, types it, or turns the wheel over the lines. It is kept for the project
//!   ([`super::lists::View::graph_time`]).
//! - **All** is from the start of the trial to now, and grows with it. A drag makes the time it showed one that stays as long.
//! - It runs along with now until a drag moves it back. Then it stands, and the graph says how far it is behind.
//! - While the circuit runs and the graph runs along, the wheel changes how much is shown and stays at now.
//! - Else the wheel keeps the time under the pointer in its place, as far as the trial goes: it shows nothing before the start, and nothing
//!   more after now than there was. That can move it back too.

use ecad_engine::simulation::graph::point_ms;
use ecad_text_macros::tr;
use ecad_widgets::pick::{Own, PickItem, PickList, PickSelect, Picked};
use eframe::egui;
use serde::{Deserialize, Deserializer, Serialize};

use super::panel::read_number;
use super::words;

const SECOND: f64 = 1_000.0;
const MINUTE: f64 = 60.0 * SECOND;
const HOUR: f64 = 60.0 * MINUTE;
/// The shortest and the longest that can be shown, and how far the wheel goes where the trial is shorter than that.
const TIMES: std::ops::RangeInclusive<f64> = 100.0..=24.0 * HOUR;
const MOST_BY_WHEEL: f64 = 10.0 * MINUTE;
/// The shortest that **All** is.
const LEAST_OF_ALL: f64 = SECOND;
/// What the list has.
const CHOICES: [TimeShown; 7] = [
    TimeShown::Ms(SECOND),
    TimeShown::Ms(5.0 * SECOND),
    TimeShown::Ms(12.0 * SECOND),
    TimeShown::Ms(30.0 * SECOND),
    TimeShown::Ms(MINUTE),
    TimeShown::Ms(5.0 * MINUTE),
    TimeShown::All,
];
const LIST: &str = "ecad.simulation.graph.time";
const LIST_W: f32 = 124.0;

/// How much time the graph shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeShown {
    /// From the start of the trial to now.
    All,
    /// So many milliseconds.
    Ms(f64),
}

impl Default for TimeShown {
    fn default() -> TimeShown {
        TimeShown::Ms(12.0 * SECOND)
    }
}

impl TimeShown {
    fn words(self) -> String {
        match self {
            TimeShown::All => tr!("simulation.graph.all").to_string(),
            TimeShown::Ms(ms) => lasting(ms),
        }
    }

    /// What it is called in the list.
    fn value(self) -> String {
        match self {
            TimeShown::All => "all".to_string(),
            TimeShown::Ms(ms) => ms.to_string(),
        }
    }
}

/// One that is not understood any more, or is no time that can be shown, is the usual one.
pub(super) fn time_or_usual<'de, D: Deserializer<'de>>(from: D) -> Result<Option<TimeShown>, D::Error> {
    let kept: Option<TimeShown> = serde_json::from_value(serde_json::Value::deserialize(from)?).unwrap_or_default();
    Ok(kept.filter(|time| match time {
        TimeShown::All => true,
        TimeShown::Ms(ms) => TIMES.contains(ms),
    }))
}

/// As fine as [`lasting`] says it.
fn rounded(ms: f64) -> f64 {
    let fine = match ms {
        ms if ms < SECOND => 10.0,
        ms if ms < MINUTE => 100.0,
        ms if ms < HOUR => SECOND,
        _ => MINUTE,
    };
    (ms / fine).round() * fine
}

/// How long something is: `0.25 s`, `7.4 s`, `1 min 30 s`, `2 h`.
pub(super) fn lasting(ms: f64) -> String {
    let ms = rounded(ms);
    if ms < MINUTE {
        return format!("{} s", words::number(ms / SECOND));
    }
    let parts = [(ms / HOUR, "h"), (ms % HOUR / MINUTE, "min"), (ms % MINUTE / SECOND, "s")];
    let parts = parts.into_iter().map(|(n, unit)| (n.floor(), unit)).filter(|(n, _)| *n > 0.0);
    parts.map(|(n, unit)| format!("{n} {unit}")).collect::<Vec<_>>().join(" ")
}

/// The milliseconds of what was typed: `2.5 s`, `90 s`, `3 min`, `1 min 30 s`, `1:30`. With no unit they are seconds. `None`: it is no time,
/// or none that can be shown.
fn read(text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase();
    let ms = if text.contains(':') { read_clock(&text)? } else { read_units(&text)? };
    Some(rounded(ms)).filter(|ms| TIMES.contains(ms))
}

/// `1:30`, `1:02:30`.
fn read_clock(text: &str) -> Option<f64> {
    let parts: Vec<f64> = text.split(':').map(read_number).collect::<Option<_>>()?;
    let is_clock = parts.len() <= 3 && parts.iter().all(|n| *n >= 0.0) && parts.iter().skip(1).all(|n| *n < 60.0);
    is_clock.then(|| parts.iter().fold(0.0, |all, n| all * 60.0 + n) * SECOND)
}

/// Numbers, each with its unit.
fn read_units(text: &str) -> Option<f64> {
    if let Some(seconds) = read_number(text) {
        return Some(seconds * SECOND);
    }
    let mut all = 0.0;
    let mut rest = text;
    while !rest.is_empty() {
        let (number, after) = rest.split_at(rest.find(char::is_alphabetic)?);
        let (unit, after) = after.split_at(after.find(|c: char| !c.is_alphabetic()).unwrap_or(after.len()));
        let by = match unit {
            "ms" => 1.0,
            "s" | "sec" => SECOND,
            "m" | "min" => MINUTE,
            "h" => HOUR,
            _ => return None,
        };
        all += read_number(number).filter(|n| *n >= 0.0)? * by;
        rest = after.trim_start();
    }
    Some(all)
}

/// What a person chose in the list.
pub(super) enum Chosen {
    Time(TimeShown),
    /// What was typed is no time that can be shown.
    NoTime(String),
}

/// The list of the time shown, `now` in it, and what was chosen.
pub(super) fn list(ui: &mut egui::Ui, now: TimeShown) -> Option<Chosen> {
    let item = |time: TimeShown| PickItem { text: time.words(), value: time.value(), ..PickItem::default() };
    let find = tr!("simulation.graph.type_time").to_string();
    let offers = PickList {
        items: CHOICES.into_iter().map(item).collect(),
        own: Some(Own { label: tr!("simulation.graph.own_time").to_string(), ask: find.clone() }),
        find,
        typed: Some(now.words()),
        mix: None,
    };
    let (value, shown) = (now.value(), now.words());
    let pick = PickSelect::new(&offers, &value, &shown, tr!("simulation.graph.time_shown")).author_id(LIST).width(LIST_W).show(ui);
    if !pick.open {
        pick.response.on_hover_text(tr!("simulation.graph.time_how"));
    }
    Some(match pick.picked? {
        Picked::Item(value) => Chosen::Time(CHOICES.into_iter().find(|time| time.value() == value)?),
        Picked::Own(typed) => read(&typed).map_or(Chosen::NoTime(typed), |ms| Chosen::Time(TimeShown::Ms(ms))),
    })
}

/// The time shown, and where its right edge stands.
#[derive(Debug, Default)]
pub(super) struct Time {
    pub(super) shown: TimeShown,
    /// The time at the right edge. `None`: it runs along with now.
    back_to: Option<f64>,
    /// While it runs along: the right edge stands here until now gets there.
    ahead: Option<f64>,
}

impl Time {
    pub(super) fn new(shown: TimeShown) -> Time {
        Time { shown, ..Time::default() }
    }

    /// Goes to now, and runs along with it.
    pub(super) fn go_to_now(&mut self) {
        (self.back_to, self.ahead) = (None, None);
    }

    /// Shows this much time. Moved back it stays there.
    pub(super) fn show(&mut self, shown: TimeShown) {
        self.shown = shown;
        self.ahead = None;
        if shown == TimeShown::All {
            self.back_to = None;
        }
    }

    /// From when to when it is where the trial is at `now` and the lines are `width` wide. Running along it goes on by about a point at a time.
    pub(super) fn ends(&mut self, now: f64, width: f64) -> [f64; 2] {
        let along = |span: f64| {
            let point = point_ms(span, width) as f64;
            (now / point).ceil() * point
        };
        let span = match self.shown {
            TimeShown::All => return [0.0, along(now.max(LEAST_OF_ALL)).max(LEAST_OF_ALL)],
            TimeShown::Ms(ms) => ms,
        };
        // Of a trial that was begun again they say nothing.
        self.back_to = self.back_to.map(|to| to.max(span)).filter(|to| *to < now);
        self.ahead = self.ahead.filter(|to| *to > now && to - span <= now);
        let to = self.back_to.or(self.ahead).unwrap_or_else(|| along(span)).max(span);
        [to - span, to]
    }

    /// How far the right edge is behind `now`. `None`: it runs along.
    pub(super) fn behind(&self, now: f64) -> Option<f64> {
        Some(now - self.back_to?).filter(|ms| *ms > 0.0)
    }

    /// Puts the right edge, which was at `was`, at `to`: up to now it runs along.
    fn stand(&mut self, to: f64, was: f64, now: f64) {
        (self.back_to, self.ahead) = if to < now { (Some(to), None) } else { (None, Some(to.min(was))) };
    }

    /// Moves it back by `ms` from `ends`, or on where that is less than 0.
    pub(super) fn drag(&mut self, ms: f64, ends: [f64; 2], now: f64) {
        let span = match self.shown {
            TimeShown::All => (ends[1] - ends[0]).clamp(*TIMES.start(), *TIMES.end()),
            TimeShown::Ms(span) => span,
        };
        self.shown = TimeShown::Ms(span);
        self.stand((ends[1] - ms).max(span), ends[1], now);
    }

    /// Shows `times` as much time as in `ends`. Where it runs along with a circuit that runs (`is_running`) it goes on to, else `at` stays in its
    /// place, or now where that is still to come. Whether that is another time.
    pub(super) fn turn(&mut self, times: f64, at: f64, [from, to]: [f64; 2], now: f64, is_running: bool) -> bool {
        // Of all there is no more to see.
        if self.shown == TimeShown::All && times >= 1.0 {
            return false;
        }
        let was = to - from;
        let most = MOST_BY_WHEEL.max(now).max(to).min(*TIMES.end());
        let span = (was * times).clamp(*TIMES.start(), most);
        self.shown = TimeShown::Ms(span);
        if is_running && self.back_to.is_none() {
            self.go_to_now();
            return true;
        }
        let at = at.min(now);
        self.stand(at + (to - at) * span / was, to, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read_as_it_is_said() {
        for (typed, said) in [
            ("2.5 s", "2.5 s"),
            ("2,5s", "2.5 s"),
            ("90 s", "1 min 30 s"),
            ("1:30", "1 min 30 s"),
            ("1 min 30 s", "1 min 30 s"),
            ("3 min", "3 min"),
            ("7", "7 s"),
            ("250 ms", "0.25 s"),
            ("1:02:30", "1 h 3 min"),
            ("2 H", "2 h"),
            ("59.96", "1 min"),
        ] {
            assert_eq!(read(typed).map(lasting).as_deref(), Some(said), "{typed}");
        }
        for typed in ["", "soon", "s", "5 5", "5 x", "-3 s", "0", "0.01 s", "25 h", "1:75", "1:2:3:4", ":", "1 min -5 s", "NaN", "inf"] {
            assert_eq!(read(typed), None, "{typed}");
        }
    }

    const WIDE: f64 = 1_000.0;

    #[test]
    fn the_wheel_keeps_the_time_under_the_pointer_and_shows_nothing_that_was_not() {
        for now in [5_000.0, 60_000.0, 3_750_000.0] {
            for shown in [TimeShown::All, TimeShown::Ms(12_000.0), TimeShown::Ms(300_000.0)] {
                for part in [0.0, 0.3, 0.9] {
                    let mut time = Time::new(shown);
                    for times in [0.8, 0.5, 0.97] {
                        let ends = time.ends(now, WIDE);
                        let at = (ends[0] + part * (ends[1] - ends[0])).min(now);
                        let part = (at - ends[0]) / (ends[1] - ends[0]);
                        assert!(time.turn(times, at, ends, now, false));
                        let [from, to] = time.ends(now, WIDE);
                        assert!((from + part * (to - from) - at).abs() < 1e-3, "{now} {shown:?} {part} {times}: {from} {to}");
                    }
                    // Longer it shows no more after now than it did, and at last all.
                    for _ in 0..80 {
                        let ends = time.ends(now, WIDE);
                        time.turn(1.25, ends[0], ends, now, false);
                        let [from, to] = time.ends(now, WIDE);
                        // Running along it ends within a point after now.
                        let point = point_ms(to - from, WIDE) as f64;
                        assert!(from >= 0.0 && (to <= ends[1].max(now + point) || from == 0.0), "{now} {shown:?}: {from} {to}");
                    }
                    assert_eq!(time.ends(now, WIDE)[0], 0.0);
                }
            }
        }
    }

    #[test]
    fn while_it_runs_the_wheel_stays_at_now_until_it_was_moved_back() {
        for shown in [TimeShown::All, TimeShown::Ms(12_000.0), TimeShown::Ms(300_000.0)] {
            let mut time = Time::new(shown);
            let mut now = 60_000.0;
            for times in [0.5, 0.8, 1.5, 0.3, 4.0] {
                let ends = time.ends(now, WIDE);
                assert!(time.turn(times, ends[0], ends, now, true));
                now += 40.0;
                let [from, to] = time.ends(now, WIDE);
                assert!(to >= now && (to - now <= point_ms(to - from, WIDE) as f64 || from == 0.0), "{shown:?} {times}: {from} {to}");
                assert_eq!(time.behind(now), None);
            }
        }
        let mut time = Time::default();
        let ends = time.ends(60_000.0, WIDE);
        time.drag(20_000.0, ends, 60_000.0);
        let ends = time.ends(60_000.0, WIDE);
        assert!(time.turn(0.5, ends[0], ends, 60_000.0, true));
        assert_eq!(time.ends(61_000.0, WIDE)[0], ends[0], "moved back it keeps its place");
    }

    #[test]
    fn it_runs_along_until_it_is_moved_back_and_begins_anew_with_the_trial() {
        let mut time = Time::default();
        assert_eq!(time.ends(3_000.0, WIDE), [0.0, 12_000.0]);
        time.drag(500.0, [0.0, 12_000.0], 3_000.0);
        assert_eq!((time.ends(3_000.0, WIDE), time.behind(3_000.0)), ([0.0, 12_000.0], None));

        let ends = time.ends(60_000.0, WIDE);
        time.drag(20_000.0, ends, 60_000.0);
        assert_eq!(time.ends(61_000.0, WIDE)[1], time.ends(90_000.0, WIDE)[1], "it stands");
        assert_eq!(time.behind(60_000.0).map(lasting).as_deref(), Some("20 s"));
        // As long as that it reaches now.
        time.show(TimeShown::Ms(300_000.0));
        assert_eq!((time.ends(60_000.0, WIDE), time.behind(60_000.0)), ([0.0, 300_000.0], None));

        time.show(TimeShown::Ms(5_000.0));
        let ends = time.ends(60_000.0, WIDE);
        time.drag(20_000.0, ends, 60_000.0);
        assert_eq!(time.ends(0.0, WIDE), [0.0, 5_000.0], "the trial began again");
        assert_eq!(time.behind(0.0), None);

        time.show(TimeShown::All);
        assert_eq!(time.ends(0.0, WIDE), [0.0, 1_000.0]);
        let [from, to] = time.ends(3_750_000.0, WIDE);
        assert!(from == 0.0 && (3_750_000.0..3_754_000.0).contains(&to), "{to}");
        // What it showed is all there is, and it does not grow any more.
        time.drag(20_000.0, [from, to], 3_750_000.0);
        assert_eq!((time.shown, time.behind(3_750_000.0)), (TimeShown::Ms(to), None));
        assert!(time.ends(3_800_000.0, WIDE)[0] > 0.0);
        let ends = time.ends(3_800_000.0, WIDE);
        time.drag(20_000.0, ends, 3_800_000.0);
        assert!(time.behind(3_800_000.0).is_some());
    }
}
