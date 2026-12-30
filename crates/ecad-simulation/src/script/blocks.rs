//! Every step a test can have, as a ready-made block to pick one from.
//!
//! # Semantics
//! - There is a block for each thing that can be done, looked for or broken, and one that waits ([`Block::ALL`]). They stand in groups
//!   ([`Group`]), as a person picks them.
//! - A block makes a step with figures that make sense for its thing ([`Block::for_thing`]), or says why it does not fit it. With no thing yet
//!   ([`Block::step`]) the step is to be given one: until then it is refused as one that has none.
//! - A step that has its thing already can be given another ([`give`]): its figures stay where that thing takes them.

use super::super::held::Held;
use super::super::model::{Kind, Names, Thing};
use super::super::run::{Fault, Run};
use super::super::signals::{Span, tidy};
use super::looks::turns;
use super::plan::plan;
use super::{Action, Check, Expect, Is, Measure, Step, Wrong};

/// How long a check waits for what moves nearly at once, and for a motor.
pub(super) const SOON_MS: u32 = 200;
pub(super) const RUN_UP_MS: u32 = 2_000;
/// How long a value takes to its high end.
pub(super) const RAMP_MS: u32 = 3_000;
/// How long a step waits.
const WAIT_MS: u32 = 500;

ecad_model::word_enum! {
    /// What a block is for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Group {
        Do,
        Expect,
        Wait,
        Fault,
    }
}

ecad_model::word_enum! {
    /// A ready-made step.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Block {
        Press,
        LetGo,
        On,
        Off,
        Trip,
        Reset,
        TurnTo,
        SetTo,
        RampTo,
        ForceTo,
        StopForcing,
        IsOn,
        IsOff,
        IsTripped,
        IsBroken,
        IsJammed,
        TurnsForward,
        TurnsBackward,
        SpeedAbove,
        SpeedBelow,
        AmpsAbove,
        AmpsBelow,
        VoltsAbove,
        VoltsBelow,
        ValueAbove,
        ValueBelow,
        IsUnderRange,
        IsOverRange,
        NoNotice,
        Wait,
        Cut,
        LoseSupply,
        Welded,
        Stuck,
        Jammed,
        BurntOut,
        Under,
        Over,
        Mend,
        GiveBack,
    }
}

/// So much of the way from the lowest of the values to the highest.
pub(super) fn part_of(takes: &Span, part: f64) -> f64 {
    let (low, high) = (takes.low.min(takes.high), takes.low.max(takes.high));
    tidy(low + part * (high - low))
}

impl Block {
    pub fn group(self) -> Group {
        match self {
            Block::Press
            | Block::LetGo
            | Block::On
            | Block::Off
            | Block::Trip
            | Block::Reset
            | Block::TurnTo
            | Block::SetTo
            | Block::RampTo
            | Block::ForceTo
            | Block::StopForcing => Group::Do,
            Block::IsOn
            | Block::IsOff
            | Block::IsTripped
            | Block::IsBroken
            | Block::IsJammed
            | Block::TurnsForward
            | Block::TurnsBackward
            | Block::SpeedAbove
            | Block::SpeedBelow
            | Block::AmpsAbove
            | Block::AmpsBelow
            | Block::VoltsAbove
            | Block::VoltsBelow
            | Block::ValueAbove
            | Block::ValueBelow
            | Block::IsUnderRange
            | Block::IsOverRange
            | Block::NoNotice => Group::Expect,
            Block::Wait => Group::Wait,
            Block::Cut
            | Block::LoseSupply
            | Block::Welded
            | Block::Stuck
            | Block::Jammed
            | Block::BurntOut
            | Block::Under
            | Block::Over
            | Block::Mend
            | Block::GiveBack => Group::Fault,
        }
    }

    /// The block that `step` is one of.
    pub fn of(step: &Step) -> Block {
        match step {
            Step::Wait { .. } => Block::Wait,
            Step::Do { action, .. } => match action {
                Action::On => Block::On,
                Action::Off => Block::Off,
                Action::Press => Block::Press,
                Action::LetGo => Block::LetGo,
                Action::Trip => Block::Trip,
                Action::Reset => Block::Reset,
                Action::Turn { .. } => Block::TurnTo,
                Action::Cut => Block::Cut,
                Action::Mend => Block::Mend,
                Action::Lose => Block::LoseSupply,
                Action::GiveBack => Block::GiveBack,
                Action::Fail { fault: Fault::Welded } => Block::Welded,
                Action::Fail { fault: Fault::CoilStuck } => Block::Stuck,
                Action::Fail { fault: Fault::Jammed } => Block::Jammed,
                Action::Fail { fault: Fault::BurntOut } => Block::BurntOut,
                Action::Fail { fault: Fault::Under } => Block::Under,
                Action::Fail { fault: Fault::Over } => Block::Over,
                Action::Force { to: Some(_) } => Block::ForceTo,
                Action::Force { to: None } => Block::StopForcing,
                Action::Set { .. } => Block::SetTo,
                Action::Ramp { .. } => Block::RampTo,
            },
            Step::Check(check) => match check.expect {
                Expect::Is(Is::On) => Block::IsOn,
                Expect::Is(Is::Off) => Block::IsOff,
                Expect::Is(Is::Tripped) => Block::IsTripped,
                Expect::Is(Is::Broken) => Block::IsBroken,
                Expect::Is(Is::Jammed) => Block::IsJammed,
                Expect::Is(Is::Forward) => Block::TurnsForward,
                Expect::Is(Is::Backward) => Block::TurnsBackward,
                Expect::Is(Is::UnderRange) => Block::IsUnderRange,
                Expect::Is(Is::OverRange) => Block::IsOverRange,
                Expect::Is(Is::NoNotice) => Block::NoNotice,
                Expect::Above { of: Measure::Speed, .. } => Block::SpeedAbove,
                Expect::Below { of: Measure::Speed, .. } => Block::SpeedBelow,
                Expect::Above { of: Measure::Amps, .. } => Block::AmpsAbove,
                Expect::Below { of: Measure::Amps, .. } => Block::AmpsBelow,
                Expect::Above { of: Measure::Volts, .. } => Block::VoltsAbove,
                Expect::Below { of: Measure::Volts, .. } => Block::VoltsBelow,
                Expect::Above { of: Measure::Value, .. } => Block::ValueAbove,
                Expect::Below { of: Measure::Value, .. } => Block::ValueBelow,
            },
        }
    }

    /// The step with nothing it is about yet.
    pub fn step(self) -> Step {
        self.about(Held::default(), None, SOON_MS)
    }

    /// The step about `thing`.
    ///
    /// # Errors
    /// [`Wrong`]: it does not fit that thing.
    pub fn for_thing(self, run: &Run, names: &dyn Names, thing: Thing) -> Result<Step, Wrong> {
        let kind = match thing {
            Thing::Part(part) => run.circuit().devices.get(part.0).and_then(|d| d.kind.as_ref()),
            Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => None,
        };
        let within_ms = if kind.is_some_and(turns) { RUN_UP_MS } else { SOON_MS };
        let mut step = self.about(Held::of(names, thing), run.circuit().takes(thing).as_ref(), within_ms);
        if let (
            Step::Check(Check { expect: Expect::Above { of: Measure::Volts, than } | Expect::Below { of: Measure::Volts, than }, .. }),
            Some(Kind::Supply(supply)),
        ) = (&mut step, kind)
        {
            *than = tidy(supply.output_volts * if self == Block::VoltsAbove { 0.9 } else { 0.1 });
        }
        plan(&step, run, names).map(|_| step)
    }

    fn about(self, what: Held, takes: Option<&Span>, within_ms: u32) -> Step {
        let part = |part: f64| takes.map(|takes| part_of(takes, part));
        let act = |what: Held, action: Action| Step::Do { action, what };
        let fail = |what: Held, fault: Fault| Step::Do { action: Action::Fail { fault }, what };
        let check = |what: Held, expect: Expect| Step::Check(Check { what, expect, within_ms: Some(within_ms), for_ms: None });
        let is = |what: Held, is: Is| check(what, Expect::Is(is));
        let above = |what: Held, of: Measure, than: f64| check(what, Expect::Above { of, than });
        let below = |what: Held, of: Measure, than: f64| check(what, Expect::Below { of, than });
        match self {
            Block::Press => act(what, Action::Press),
            Block::LetGo => act(what, Action::LetGo),
            Block::On => act(what, Action::On),
            Block::Off => act(what, Action::Off),
            Block::Trip => act(what, Action::Trip),
            Block::Reset => act(what, Action::Reset),
            Block::TurnTo => act(what, Action::Turn { to: 1 }),
            Block::SetTo => act(what, Action::Set { to: part(0.5).unwrap_or(0.0) }),
            Block::RampTo => act(what, Action::Ramp { to: takes.map_or(0.0, |takes| takes.high), over_ms: RAMP_MS }),
            Block::ForceTo => act(what, Action::Force { to: Some(part(0.5).unwrap_or(1.0)) }),
            Block::StopForcing => act(what, Action::Force { to: None }),
            Block::IsOn => is(what, Is::On),
            Block::IsOff => is(what, Is::Off),
            Block::IsTripped => is(what, Is::Tripped),
            Block::IsBroken => is(what, Is::Broken),
            Block::IsJammed => is(what, Is::Jammed),
            Block::TurnsForward => is(what, Is::Forward),
            Block::TurnsBackward => is(what, Is::Backward),
            Block::SpeedAbove => above(what, Measure::Speed, 95.0),
            Block::SpeedBelow => below(what, Measure::Speed, 5.0),
            Block::AmpsAbove => above(what, Measure::Amps, 0.1),
            Block::AmpsBelow => below(what, Measure::Amps, 0.1),
            Block::VoltsAbove => above(what, Measure::Volts, 20.0),
            Block::VoltsBelow => below(what, Measure::Volts, 5.0),
            Block::ValueAbove => above(what, Measure::Value, part(0.9).unwrap_or(0.0)),
            Block::ValueBelow => below(what, Measure::Value, part(0.1).unwrap_or(0.0)),
            Block::IsUnderRange => is(what, Is::UnderRange),
            Block::IsOverRange => is(what, Is::OverRange),
            Block::NoNotice => is(what, Is::NoNotice),
            Block::Wait => Step::Wait { ms: WAIT_MS },
            Block::Cut => act(what, Action::Cut),
            Block::LoseSupply => act(what, Action::Lose),
            Block::Welded => fail(what, Fault::Welded),
            Block::Stuck => fail(what, Fault::CoilStuck),
            Block::Jammed => fail(what, Fault::Jammed),
            Block::BurntOut => fail(what, Fault::BurntOut),
            Block::Under => fail(what, Fault::Under),
            Block::Over => fail(what, Fault::Over),
            Block::Mend => act(what, Action::Mend),
            Block::GiveBack => act(what, Action::GiveBack),
        }
    }
}

/// `step` about `thing` in place of what it was about. Figures that thing does not take, and the time of one that had nothing yet, are as its
/// block has them.
///
/// # Errors
/// [`Wrong`]: such a step does not fit that thing.
pub fn give(step: &Step, run: &Run, names: &dyn Names, thing: Thing) -> Result<Step, Wrong> {
    let mut given = step.clone();
    let Some(what) = given.what_mut() else { return Ok(given) };
    if what.is_none() {
        return Block::of(step).for_thing(run, names, thing);
    }
    *what = Held::of(names, thing);
    if plan(&given, run, names).is_ok() { Ok(given) } else { Block::of(step).for_thing(run, names, thing) }
}
