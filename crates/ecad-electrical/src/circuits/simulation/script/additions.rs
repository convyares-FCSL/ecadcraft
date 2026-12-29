//! The steps that can be added to a test for a thing, with values that make sense.
//!
//! # Semantics
//! - Every step fits its thing: a test is not refused for it.
//! - What works the thing comes first, then the checks of it, then what makes a fault or has an input read what it does not have.
//! - One way of saying a thing is enough: a button is pressed and let go, and not turned on as well.
//! - A check has some time to come true: a contactor takes 20 ms and a motor runs up.

use super::super::held::Held;
use super::super::model::{Device, Kind, Names, Thing};
use super::super::run::{Fault, Run};
use super::super::signals::{Span, tidy};
use super::looks::turns;
use super::plan::{Worked, plan, worked};
use super::{Action, Check, Expect, Is, Measure, Step};

/// How long a check waits for what moves nearly at once, and for a motor.
const SOON_MS: u32 = 200;
const RUN_UP_MS: u32 = 2_000;
/// How long a value takes to its high end.
const RAMP_MS: u32 = 3_000;

/// The steps for `thing`, the best first. Each reads as a sentence. None for what can neither be worked nor looked at.
pub fn steps_for(run: &Run, names: &dyn Names, thing: Thing) -> Vec<Step> {
    let what = Held::of(names, thing);
    let device = match thing {
        Thing::Part(part) => run.circuit().devices.get(part.0),
        Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => None,
    };
    let kind = device.and_then(|d| d.kind.as_ref());
    let takes = run.circuit().takes(thing);
    let turns = kind.is_some_and(turns);

    let (first, last) = actions(thing, device, takes.as_ref());
    let within_ms = Some(if turns { RUN_UP_MS } else { SOON_MS });
    let act = |action: Action| Step::Do { action, what: what.clone() };
    let check = |expect: Expect| Step::Check(Check { what: what.clone(), expect, within_ms, for_ms: None });
    let mut steps: Vec<Step> = first.into_iter().map(act).collect();
    steps.extend(checks(kind, takes.as_ref()).into_iter().map(check));
    steps.extend(last.into_iter().map(act));
    steps.retain(|step| plan(step, run, names).is_ok());
    steps
}

/// So much of the way from the lowest of the values to the highest.
fn part_of(takes: &Span, part: f64) -> f64 {
    let (low, high) = (takes.low.min(takes.high), takes.low.max(takes.high));
    tidy(low + part * (high - low))
}

/// What is done to a thing: before the checks, and after them.
fn actions(thing: Thing, device: Option<&Device>, takes: Option<&Span>) -> (Vec<Action>, Vec<Action>) {
    let fail = |fault: Fault| Action::Fail { fault };
    let by_value = |takes: &Span| vec![Action::Set { to: part_of(takes, 0.5) }, Action::Ramp { to: takes.high, over_ms: RAMP_MS }];
    match (thing, takes) {
        (Thing::Input(..), Some(takes)) => (Vec::new(), vec![Action::Force { to: Some(part_of(takes, 0.5)) }, Action::Force { to: None }]),
        (Thing::Input(..), None) => (Vec::new(), [Some(1.0), Some(0.0), None].map(|to| Action::Force { to }).to_vec()),
        (Thing::Part(_) | Thing::Output(..) | Thing::Wire(_) | Thing::Mains(_), Some(takes)) => (by_value(takes), Vec::new()),
        (Thing::Output(..), None) => (vec![Action::On, Action::Off], Vec::new()),
        (Thing::Wire(_), None) => (Vec::new(), vec![Action::Cut, Action::Mend]),
        (Thing::Mains(_), None) => (Vec::new(), vec![Action::Lose, Action::GiveBack]),
        (Thing::Part(_), None) => match device.map_or(Worked::Nothing, worked) {
            Worked::SpringsBack => (vec![Action::Press, Action::LetGo], Vec::new()),
            Worked::Stays | Worked::Sensed { .. } | Worked::Switched { trips: false } => (vec![Action::On, Action::Off], Vec::new()),
            Worked::Turns { positions } => ((0..positions).map(|to| Action::Turn { to }).collect(), Vec::new()),
            Worked::Switched { trips: true } => (vec![Action::On, Action::Off, Action::Trip, Action::Reset], Vec::new()),
            Worked::TripsOnly | Worked::Drive => (vec![Action::Trip, Action::Reset], Vec::new()),
            Worked::Supply => (Vec::new(), vec![Action::Lose, Action::GiveBack]),
            Worked::Coil => (Vec::new(), vec![fail(Fault::Welded), fail(Fault::CoilStuck), Action::Mend]),
            Worked::Load { .. } => (Vec::new(), vec![fail(Fault::Jammed), fail(Fault::BurntOut), Action::Mend]),
            Worked::Electronics | Worked::Nothing => (Vec::new(), Vec::new()),
        },
    }
}

/// What a thing can be looked at for. Those that do not fit it are left out later.
fn checks(kind: Option<&Kind>, takes: Option<&Span>) -> Vec<Expect> {
    let between = |of: Measure, high: f64, low: f64| [Expect::Above { of, than: high }, Expect::Below { of, than: low }];
    let mut out: Vec<Expect> = Vec::new();
    out.extend(takes.into_iter().flat_map(|takes| between(Measure::Value, part_of(takes, 0.9), part_of(takes, 0.1))));
    out.extend([Is::On, Is::Off].map(Expect::Is));
    if let Some(Kind::Supply(supply)) = kind {
        out.extend(between(Measure::Volts, tidy(0.9 * supply.output_volts), tidy(0.1 * supply.output_volts)));
    }
    out.extend(between(Measure::Speed, 95.0, 5.0));
    out.extend([Is::Forward, Is::Backward, Is::Tripped, Is::NoNotice].map(Expect::Is));
    out
}
