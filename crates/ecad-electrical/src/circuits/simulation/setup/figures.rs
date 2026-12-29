//! The figures a simulation works with, each by a name of its own.
//!
//! # Semantics
//! - A name ends in its unit: `_ms`, or `_percent` of what the device is made for.
//! - Each has a range outside which it makes no sense. Two that go together keep their order: a coil lets go under what it pulls in at.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use ecad_model::naming::words::Word;

use super::super::model::Figures;
use super::super::script::{Action, Step, Wrong};
use super::{Place as At, Placed};

ecad_model::word_enum! {
    /// A figure of [`Figures`] that a person can change.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Setting {
        /// A coil pulls in, and a supply or a load works, from this part of its voltage.
        CoilPullsInPercent,
        /// A coil lets go under this part of its voltage.
        CoilLetsGoPercent,
        /// From a coil's voltage to its contacts moving.
        CoilPullsInMs,
        /// From the loss of a coil's voltage to its contacts moving.
        CoilLetsGoMs,
        /// Over this part of its voltage a device says it is too high.
        VoltageTooHighPercent,
        /// Over this part of its voltage a device breaks.
        VoltageBreaksPercent,
        /// A breaker, a fuse or a supply carries this part of its rating for good.
        BreakerHoldsPercent,
        /// Above that it trips after this time.
        BreakerTripsMs,
        /// A motor takes this time to its full speed, and from it to a stand.
        MotorRunsUpMs,
        /// The time of a timer that does not say its own.
        TimerMs,
        /// An input of a PLC reads 1 from this part of its voltage.
        InputOnPercent,
        /// An input of a PLC reads 0 under this part of its voltage.
        InputOffPercent,
    }
}

/// A figure in its place.
enum Place<'f> {
    Part(&'f mut f64),
    Ms(&'f mut u32),
}

impl Setting {
    fn place(self, of: &mut Figures) -> Place<'_> {
        match self {
            Setting::CoilPullsInPercent => Place::Part(&mut of.pull_in),
            Setting::CoilLetsGoPercent => Place::Part(&mut of.let_go),
            Setting::CoilPullsInMs => Place::Ms(&mut of.pull_in_ms),
            Setting::CoilLetsGoMs => Place::Ms(&mut of.let_go_ms),
            Setting::VoltageTooHighPercent => Place::Part(&mut of.too_high),
            Setting::VoltageBreaksPercent => Place::Part(&mut of.breaks),
            Setting::BreakerHoldsPercent => Place::Part(&mut of.holds),
            Setting::BreakerTripsMs => Place::Ms(&mut of.trips_ms),
            Setting::MotorRunsUpMs => Place::Ms(&mut of.run_up_ms),
            Setting::TimerMs => Place::Ms(&mut of.timer_ms),
            Setting::InputOnPercent => Place::Part(&mut of.input_on),
            Setting::InputOffPercent => Place::Part(&mut of.input_off),
        }
    }

    /// `ms` or `%`.
    pub fn unit(self) -> &'static str {
        match self.place(&mut Figures::default()) {
            Place::Part(_) => "%",
            Place::Ms(_) => "ms",
        }
    }

    /// What a figure is, for whoever sets it.
    pub fn means(self) -> &'static str {
        match self {
            Setting::CoilPullsInPercent => "A coil pulls in, and a supply or a load works, from this part of its voltage",
            Setting::CoilLetsGoPercent => "A coil lets go under this part of its voltage",
            Setting::CoilPullsInMs => "From a coil's voltage to its contacts moving",
            Setting::CoilLetsGoMs => "From the loss of a coil's voltage to its contacts moving",
            Setting::VoltageTooHighPercent => "Over this part of its voltage a device says it is too high",
            Setting::VoltageBreaksPercent => "Over this part of its voltage a device breaks",
            Setting::BreakerHoldsPercent => "A breaker, a fuse or a supply carries this part of its rating for good",
            Setting::BreakerTripsMs => "Above that it trips after this time",
            Setting::MotorRunsUpMs => "A motor takes this time to its full speed, and from it to a stand",
            Setting::TimerMs => "The time of a timer that does not say its own",
            Setting::InputOnPercent => "An input of a PLC reads 1 from this part of its voltage",
            Setting::InputOffPercent => "An input of a PLC reads 0 under this part of its voltage",
        }
    }

    /// The values it takes, in its unit.
    pub fn takes(self) -> RangeInclusive<f64> {
        match self {
            Setting::CoilPullsInPercent => 50.0..=100.0,
            Setting::CoilLetsGoPercent => 5.0..=100.0,
            Setting::CoilPullsInMs | Setting::CoilLetsGoMs => 1.0..=1_000.0,
            Setting::VoltageTooHighPercent | Setting::BreakerHoldsPercent => 100.0..=200.0,
            Setting::VoltageBreaksPercent => 100.0..=500.0,
            Setting::BreakerTripsMs | Setting::TimerMs => 1.0..=3_600_000.0,
            Setting::MotorRunsUpMs => 1.0..=600_000.0,
            Setting::InputOnPercent | Setting::InputOffPercent => 5.0..=100.0,
        }
    }

    /// What it is when nobody says anything else.
    pub fn usual(self) -> f64 {
        self.of(&mut Figures::default())
    }

    fn of(self, figures: &mut Figures) -> f64 {
        match self.place(figures) {
            Place::Part(part) => (*part * 1e5).round() / 1e3,
            Place::Ms(ms) => f64::from(*ms),
        }
    }

    /// Refuses a value outside its range.
    pub(super) fn check(self, value: f64) -> Result<f64, Wrong> {
        let takes = self.takes();
        if takes.contains(&value) {
            return Ok(value);
        }
        let step = Box::new(Step::Do { action: Action::Set { to: value }, what: self.word().to_string() });
        Err(Wrong::Outside { step, takes: format!("{}..{} {}", takes.start(), takes.end(), self.unit()) })
    }
}

/// Of two that go together the lower one first.
const IN_ORDER: [(Setting, Setting); 3] = [
    (Setting::CoilLetsGoPercent, Setting::CoilPullsInPercent),
    (Setting::InputOffPercent, Setting::InputOnPercent),
    (Setting::VoltageTooHighPercent, Setting::VoltageBreaksPercent),
];

/// The usual figures with these changed, and what is wrong with them.
pub(super) fn made(changed: &BTreeMap<Setting, f64>, wrong: &mut Vec<Placed>) -> Figures {
    let mut figures = Figures::default();
    let before = wrong.len();
    let mut refuse = |why: Wrong| wrong.push((At::Figures, why));
    for (setting, value) in changed {
        match setting.check(*value) {
            Ok(value) => match setting.place(&mut figures) {
                Place::Part(part) => *part = value / 100.0,
                // Its range fits.
                Place::Ms(ms) => *ms = value.round() as u32,
            },
            Err(why) => refuse(why),
        }
    }
    if wrong.len() == before {
        for (low, high) in IN_ORDER {
            if low.of(&mut figures) > high.of(&mut figures) {
                wrong.push((At::Figures, Wrong::Order { low: low.word(), high: high.word() }));
            }
        }
    }
    figures
}
