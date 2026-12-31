//! A step as a sentence.

use std::fmt;

use super::super::model::{Names, Thing};
use super::super::names::PositionNames;
use super::super::run::Fault;
use super::{Action, Check, Expect, Is, Measure, Step};
use ecad_electrical::checks::Sentence;

impl Step {
    /// What it does or looks at, with its thing and its figures filled in.
    pub fn sentence(&self) -> Sentence {
        match self {
            Step::Do { action, what } => action.sentence().with("what", what.name.as_str()),
            Step::Wait { ms } => Sentence::new("wait {ms} ms").with("ms", *ms),
            Step::Check(check) => check.sentence(),
        }
    }

    /// [`Step::sentence`], with the position a selector is turned to by its name in `positions`, those of the thing it is about.
    pub fn sentence_with(&self, positions: &PositionNames) -> Sentence {
        if let Step::Do { action: Action::Turn { to }, what } = self
            && let Some(name) = positions.own(*to)
        {
            return Sentence::new("turn {what} to {to}").with("what", what.name.as_str()).with("to", name);
        }
        self.sentence()
    }

    /// What the positions are called that this step turns something to. Empty: the drawing does not say, or it turns nothing.
    pub fn positions(&self, names: &dyn Names) -> PositionNames {
        let Step::Do { action: Action::Turn { .. }, what } = self else { return PositionNames::default() };
        let Ok(Thing::Part(part)) = what.thing(names) else { return PositionNames::default() };
        names.positions(part).cloned().unwrap_or_default()
    }

    /// [`Step::sentence`], with a position as the drawing of `names` calls it.
    pub fn sentence_in(&self, names: &dyn Names) -> Sentence {
        self.sentence_with(&self.positions(names))
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.sentence().fmt(f)
    }
}

impl Action {
    /// Without its thing, `what`.
    fn sentence(self) -> Sentence {
        // A value is said as it was written.
        let to = |sentence: Sentence, to: f64| sentence.with("to", to.to_string());
        match self {
            Action::On => Sentence::new("turn on {what}"),
            Action::Off => Sentence::new("turn off {what}"),
            Action::Press => Sentence::new("press {what}"),
            Action::LetGo => Sentence::new("let go of {what}"),
            Action::Trip => Sentence::new("trip {what}"),
            Action::Reset => Sentence::new("reset {what}"),
            Action::Turn { to } => Sentence::new("turn {what} to position {to}").with("to", to),
            Action::Cut => Sentence::new("cut {what}"),
            Action::Mend => Sentence::new("mend {what}"),
            Action::Lose => Sentence::new("lose {what}"),
            Action::GiveBack => Sentence::new("give back {what}"),
            Action::Fail { fault: Fault::Welded } => Sentence::new("weld the contacts of {what}"),
            Action::Fail { fault: Fault::CoilStuck } => Sentence::new("have the contacts of {what} stick"),
            Action::Fail { fault: Fault::Jammed } => Sentence::new("jam {what}"),
            Action::Fail { fault: Fault::BurntOut } => Sentence::new("burn out {what}"),
            Action::Fail { fault: Fault::Under } => Sentence::new("have {what} give less than its range"),
            Action::Fail { fault: Fault::Over } => Sentence::new("have {what} give more than its range"),
            Action::Force { to: Some(value) } => to(Sentence::new("force {what} to {to}"), value),
            Action::Force { to: None } => Sentence::new("stop forcing {what}"),
            Action::Set { to: value } => to(Sentence::new("set {what} to {to}"), value),
            Action::Ramp { to: value, over_ms } => to(Sentence::new("ramp {what} to {to} over {over_ms} ms"), value).with("over_ms", over_ms),
        }
    }
}

impl Check {
    fn sentence(&self) -> Sentence {
        let sentence = match (self.within_ms, self.for_ms) {
            (None, None) => Sentence::new("check {what} {expect}"),
            (Some(within), None) => Sentence::new("check {what} {expect} within {within_ms} ms").with("within_ms", within),
            (None, Some(stays)) => Sentence::new("check {what} {expect} for {for_ms} ms").with("for_ms", stays),
            (Some(within), Some(stays)) => {
                Sentence::new("check {what} {expect} within {within_ms} ms for {for_ms} ms").with("within_ms", within).with("for_ms", stays)
            }
        };
        sentence.with("what", self.what.name.as_str()).with("expect", self.expect.sentence())
    }
}

impl Expect {
    /// What is expected of a thing: `is on`, `has more than 3.5 A`.
    pub fn sentence(self) -> Sentence {
        let (sentence, than) = match self {
            Expect::Is(is) => return is.sentence(),
            Expect::Above { of: Measure::Speed, than } => (Sentence::new("turns at more than {than} %"), than),
            Expect::Below { of: Measure::Speed, than } => (Sentence::new("turns at less than {than} %"), than),
            Expect::Above { of: Measure::Value, than } => (Sentence::new("is above {than}"), than),
            Expect::Below { of: Measure::Value, than } => (Sentence::new("is below {than}"), than),
            Expect::Above { of: Measure::Amps, than } => (Sentence::new("has more than {than} A"), than),
            Expect::Below { of: Measure::Amps, than } => (Sentence::new("has less than {than} A"), than),
            Expect::Above { of: Measure::Volts, than } => (Sentence::new("has more than {than} V"), than),
            Expect::Below { of: Measure::Volts, than } => (Sentence::new("has less than {than} V"), than),
        };
        sentence.with("than", than.to_string())
    }
}

impl Is {
    pub(super) fn sentence(self) -> Sentence {
        match self {
            Is::On => Sentence::new("is on"),
            Is::Off => Sentence::new("is off"),
            Is::Tripped => Sentence::new("is tripped"),
            Is::Broken => Sentence::new("is broken"),
            Is::Jammed => Sentence::new("is jammed"),
            Is::Forward => Sentence::new("turns forward"),
            Is::Backward => Sentence::new("turns backward"),
            Is::UnderRange => Sentence::new("is under its range"),
            Is::OverRange => Sentence::new("is over its range"),
            Is::NoNotice => Sentence::new("has no notice"),
        }
    }
}

impl Measure {
    pub fn unit(self) -> &'static str {
        match self {
            Measure::Amps => "A",
            Measure::Volts => "V",
            Measure::Speed => "%",
            Measure::Value => "",
        }
    }
}
