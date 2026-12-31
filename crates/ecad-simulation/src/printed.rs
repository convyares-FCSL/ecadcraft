//! What the pages of the test results say, in the language the project prints in.
//!
//! # Semantics
//! - A check reads as in the list of its steps: `-K01 = ON`, `-M01 speed > 99 %`. What is done reads as its own sentence, with a capital.
//!
//! Excluded: where any of it stands on a page.

use ecad_model::Document;

use super::model::Names;
use super::run::Then;
use super::script::{Check, Expect, Is, Measure, Step};
use super::setup::kinds::GivenKind;
use super::setup::{Breakers, Setup};
use ecad_electrical::checks::{Fill, Sentence};
use ecad_electrical::defaults::print;
use ecad_electrical::language::{Language, Prints};

/// Words, and whether they are strong.
pub type Run = (String, bool);

pub fn plain(text: impl Into<String>) -> Run {
    (text.into(), false)
}

pub fn strong(text: impl Into<String>) -> Run {
    (text.into(), true)
}

/// The name of a test, or that it has none.
pub fn named(lang: Language, name: &str) -> &str {
    if name.trim().is_empty() { lang.say("Test without a name") } else { name }
}

/// The day of `moment`, that is written as `2026-01-31 14:05`, as the project writes a date.
pub fn day(doc: &Document, moment: &str) -> String {
    print::date_text(doc, moment.split(' ').next().unwrap_or_default())
}

/// [`day`] with its time.
pub fn day_and_time(doc: &Document, moment: &str) -> String {
    let time = moment.split_once(' ').map(|(_, time)| time).unwrap_or_default();
    format!("{}, {time}", day(doc, moment))
}

/// Why a test that ran has no result to print.
pub fn not_kept() -> Sentence {
    Sentence::new("its result is not kept any more")
}

/// Why a test that nobody ran has none.
pub fn never_ran() -> Sentence {
    Sentence::new("there is no result yet")
}

/// Why a test that a person stopped has none. `step` is counted from 1.
pub fn stopped(step: usize) -> Sentence {
    Sentence::new("it was stopped by hand at step {n}").with("n", step)
}

/// `12.5`: more than three decimals are only rounding.
fn number(x: f64) -> String {
    ((x * 1000.0).round() / 1000.0 + 0.0).to_string()
}

/// `200 ms`, `2 s`, `1.5 s`: a time a person gave.
fn given_time(ms: u32) -> String {
    if ms < 1000 { format!("{ms} ms") } else { format!("{} s", number(f64::from(ms) / 1000.0)) }
}

/// `20 ms`, `1.020 s`: a time that was measured.
pub fn measured_time(ms: u64) -> String {
    if ms < 1000 { format!("{ms} ms") } else { format!("{:.3} s", ms as f64 / 1000.0) }
}

/// With a capital at its beginning.
pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What is expected, as the lists of steps have it.
fn expected(expect: Expect) -> &'static str {
    match expect {
        Expect::Is(is) => match is {
            Is::On => "= ON",
            Is::Off => "= OFF",
            Is::Tripped => "= tripped",
            Is::Broken => "= broken",
            Is::Jammed => "= jammed",
            Is::Forward => "turns forward",
            Is::Backward => "turns backward",
            Is::UnderRange => "= under range",
            Is::OverRange => "= over range",
            Is::NoNotice => "no notice",
        },
        Expect::Above { of: Measure::Speed, .. } => "speed >",
        Expect::Below { of: Measure::Speed, .. } => "speed <",
        Expect::Above { of: Measure::Amps, .. } => "amps >",
        Expect::Below { of: Measure::Amps, .. } => "amps <",
        Expect::Above { of: Measure::Volts, .. } => "volts >",
        Expect::Below { of: Measure::Volts, .. } => "volts <",
        Expect::Above { of: Measure::Value, .. } => "value >",
        Expect::Below { of: Measure::Value, .. } => "value <",
    }
}

/// `= ON`, `speed > 99 %`.
fn expects(lang: Language, expect: Expect) -> String {
    let words = lang.say(expected(expect));
    match expect {
        Expect::Is(_) => words.to_string(),
        Expect::Above { of, than } | Expect::Below { of, than } => format!("{words} {} {}", number(than), of.unit()).trim_end().to_string(),
    }
}

/// What a step does. `names`: those of the drawing it is said of; without them a position has its number.
fn done(lang: Language, step: &Step, names: Option<&dyn Names>) -> String {
    lang.said(&names.map_or_else(|| step.sentence(), |names| step.sentence_in(names)))
}

/// A step in words. What is done is strong, of a check the thing it looks at. `names`: as the drawing it ran on has them.
pub fn step(lang: Language, step: &Step, names: Option<&dyn Names>) -> Vec<Run> {
    match step {
        Step::Check(check) => vec![strong(check.what.name.clone()), plain(format!(" {}", expects(lang, check.expect)))],
        Step::Wait { ms } => vec![strong(capital(&lang.said(&Sentence::new("wait {time}").with("time", given_time(*ms)))))],
        Step::Do { .. } => vec![strong(capital(&done(lang, step, names)))],
    }
}

/// How long a check has.
pub fn allowed(lang: Language, check: &Check) -> String {
    let sentence = match (check.within_ms, check.for_ms) {
        (None, None) => Sentence::new("at once"),
        (Some(within), None) => Sentence::new("within {within}").with("within", given_time(within)),
        (None, Some(stays)) => Sentence::new("for {time}").with("time", given_time(stays)),
        (Some(within), Some(stays)) => {
            Sentence::new("within {within}, then for {time}").with("within", given_time(within)).with("time", given_time(stays))
        }
    };
    lang.said(&sentence)
}

/// What a check that failed expected: `OFF for 1 s`.
pub fn wanted(lang: Language, check: &Check) -> Vec<Run> {
    let what = expects(lang, check.expect);
    let mut out = vec![strong(what.trim_start_matches('=').trim_start().to_string())];
    if check.within_ms.is_some() || check.for_ms.is_some() {
        out.push(plain(format!(" {}", allowed(lang, check))));
    }
    out
}

fn given(lang: Language, form: &GivenKind) -> String {
    let all: Vec<&str> = std::iter::once(form).chain(&form.also).map(|form| lang.say(form.is.name())).collect();
    format!("{}: {}", form.of.name(), all.join(", "))
}

/// Each thing `setup` says of how a circuit begins, but for the supply.
fn begins(lang: Language, setup: &Setup, names: Option<&dyn Names>) -> Vec<String> {
    let breakers = setup.breakers.map(|breakers| match breakers {
        Breakers::On => lang.say("Breakers on").to_string(),
        Breakers::Off => lang.say("Breakers off").to_string(),
    });
    let start = setup.start.iter().map(|step| done(lang, step, names));
    let kinds = setup.kinds.iter().map(|form| given(lang, form));
    let sensors = setup.sensors.iter().map(|follower| {
        let sentence = match follower.then {
            Then::On => Sentence::new("{sensor} goes on {ms} ms after {device} runs"),
            Then::Off => Sentence::new("{sensor} goes off {ms} ms after {device} runs"),
            Then::To(to) => Sentence::new("{sensor} goes to {to} in {ms} ms while {device} runs").with("to", to.to_string()),
        };
        let sentence = sentence.with("sensor", follower.sensor.name.as_str()).with("device", follower.follows.name.as_str());
        lang.said(&sentence.with("ms", follower.after_ms))
    });
    let figures = setup.figures.iter().map(|(of, value)| format!("{}: {} {}", lang.say(of.means()), number(*value), of.unit()));
    breakers.into_iter().chain(start).chain(kinds).chain(sensors).chain(figures).collect()
}

/// How every test begins that does not say otherwise.
pub fn at_the_start(lang: Language, settings: &Setup, names: &dyn Names) -> String {
    let own = begins(lang, settings, Some(names));
    let own = if own.is_empty() { lang.say("Breakers on, nothing pressed").to_string() } else { own.join("; ") };
    lang.said(&Sentence::new("{start}. A test that begins otherwise says so.").with("start", own))
}

/// How a test with this `setup` begins otherwise than the `settings` have it.
pub fn begins_otherwise(lang: Language, setup: &Setup, settings: &Setup, names: Option<&dyn Names>) -> String {
    let usual = begins(lang, settings, names);
    let supply = setup.supply.filter(|own| Some(*own) != settings.supply);
    let supply = supply.map(|own| lang.said(&Sentence::new("supply {supply}").with("supply", own.to_string())));
    let own: Vec<String> = supply.into_iter().chain(begins(lang, setup, names).into_iter().filter(|one| !usual.contains(one))).collect();
    if own.is_empty() { lang.say("as in the summary").to_string() } else { own.join("; ") }
}

/// A sentence with a count in it, that is another for one.
pub fn counted(lang: Language, n: usize, one: &'static str, more: &'static str) -> String {
    lang.said(&Sentence::new(if n == 1 { one } else { more }).with("n", Fill::from(n)))
}
