//! A step as a sentence.

use std::fmt;

use super::super::run::Fault;
use super::{Action, Check, Expect, Is, Measure, Step};

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::Do { action, what } => done(*action, what, f),
            Step::Wait { ms } => write!(f, "wait {ms} ms"),
            Step::Check(check) => check.fmt(f),
        }
    }
}

fn done(action: Action, what: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match action {
        Action::On => write!(f, "turn on {what}"),
        Action::Off => write!(f, "turn off {what}"),
        Action::Press => write!(f, "press {what}"),
        Action::LetGo => write!(f, "let go of {what}"),
        Action::Trip => write!(f, "trip {what}"),
        Action::Reset => write!(f, "reset {what}"),
        Action::Turn { to } => write!(f, "turn {what} to position {to}"),
        Action::Cut => write!(f, "cut {what}"),
        Action::Mend => write!(f, "mend {what}"),
        Action::Lose => write!(f, "lose {what}"),
        Action::GiveBack => write!(f, "give back {what}"),
        Action::Fail { fault: Fault::Welded } => write!(f, "weld the contacts of {what}"),
        Action::Fail { fault: Fault::CoilStuck } => write!(f, "have the contacts of {what} stick"),
        Action::Fail { fault: Fault::Jammed } => write!(f, "jam {what}"),
        Action::Fail { fault: Fault::BurntOut } => write!(f, "burn out {what}"),
        Action::Force { to: Some(to) } => write!(f, "force {what} to {to}"),
        Action::Force { to: None } => write!(f, "stop forcing {what}"),
        Action::Set { to } => write!(f, "set {what} to {to}"),
        Action::Ramp { to, over_ms } => write!(f, "ramp {what} to {to} over {over_ms} ms"),
    }
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "check {} {}", self.what, self.expect)?;
        if let Some(ms) = self.within_ms {
            write!(f, " within {ms} ms")?;
        }
        if let Some(ms) = self.for_ms {
            write!(f, " for {ms} ms")?;
        }
        Ok(())
    }
}

impl fmt::Display for Expect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expect::Is(is) => is.fmt(f),
            Expect::Above { of: Measure::Speed, than } => write!(f, "turns at more than {than} %"),
            Expect::Below { of: Measure::Speed, than } => write!(f, "turns at less than {than} %"),
            Expect::Above { of: Measure::Value, than } => write!(f, "is above {than}"),
            Expect::Below { of: Measure::Value, than } => write!(f, "is below {than}"),
            Expect::Above { of, than } => write!(f, "has more than {than} {}", of.unit()),
            Expect::Below { of, than } => write!(f, "has less than {than} {}", of.unit()),
        }
    }
}

impl fmt::Display for Is {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Is::On => "is on",
            Is::Off => "is off",
            Is::Tripped => "is tripped",
            Is::Broken => "is broken",
            Is::Jammed => "is jammed",
            Is::Forward => "turns forward",
            Is::Backward => "turns backward",
            Is::NoNotice => "has no notice",
        })
    }
}

impl Measure {
    pub(super) fn unit(self) -> &'static str {
        match self {
            Measure::Amps => "A",
            Measure::Volts => "V",
            Measure::Speed => "%",
            Measure::Value => "",
        }
    }
}
