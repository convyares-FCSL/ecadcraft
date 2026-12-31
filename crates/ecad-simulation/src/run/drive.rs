//! Drives and soft starters.
//!
//! # Semantics
//! - A drive runs while it has its supply, its safe stop is closed, it is enabled and it has not tripped. It takes its times to get to the speed
//!   it is set to and back, and gives its motor its phases until it stands.
//! - **When its safe stop opens,** or it trips or loses its supply, it gives nothing from that moment, and the motor runs down by itself.
//!   After a safe stop or a trip it stays off until its enable has gone off: one that stays on does not start it again, and that is said. One
//!   that has no enable runs again.
//! - What switches it and expects a test pulse is on while just that comes to it.
//! - To turn the other way it comes to a stand first.
//! - Its motor turns at the speed the drive has, whichever contactor lies between the two; switched on to one that runs, it runs up in the time
//!   of a motor.
//! - It trips when its phases are joined with nothing between, or when a person trips it, and stays so until it is reset.

use std::collections::BTreeSet;

use super::super::model::{Drive, DriveSpeed, Figures, Kind, Point, Shows};
use super::super::pulses::PulseAt;
use super::super::signals::{Carries, Span, carries};
use super::super::solve::{CLEAR_VOLTS, CURRENT_INPUT, Solution};
use super::felt::{Felt, Over, Taker, across, is_enough};
use super::notices::What;
use super::parts::Standing;
use super::safety::wrong_pulse;
use super::{Run, State};

/// What an input that switches a drive is made for, in volts.
const INPUT_VOLTS: f64 = 24.0;
/// Under so many mA a signal of 4 to 20 mA is lost.
const LOST_UNDER: f64 = 3.6;

#[derive(Debug, Clone)]
pub(super) struct DrivePart {
    made: Drive,
    /// Between each two of its phases.
    input: Vec<Taker>,
    pub(super) broken: Option<Over>,
    pub(super) tripped: bool,
    /// Why, when that was by itself.
    shut: Option<What>,
    stands: Stands,
}

/// How it stands.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Stands {
    fed: bool,
    is_safe: bool,
    enabled: bool,
    /// It does not run before its enable has been off.
    waits: bool,
    /// From -1, full speed backward, to 1.
    speed: f64,
    /// Whether the phases it gives turn forward. `None`: it gives none.
    gives: Option<bool>,
}

/// What a motor on a drive is to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Driven {
    /// The speed of the drive, from 0 to 1.
    pub(super) speed: f64,
    /// How fast it changes, as a part of the full speed in a millisecond.
    pub(super) by_ms: f64,
}

/// Whether something switches a drive on by these two points ([`Drive`]).
fn is_on(now: &Solution, figures: &Figures, ends: [Point; 2]) -> bool {
    if ends.iter().any(|at| now.sees(*at).is_some()) {
        return now.comes_back(ends);
    }
    let has_voltage = is_enough(across(now, ends), Some(INPUT_VOLTS), figures.input_on);
    has_voltage || (now.is_made(ends) && now.island(ends[0]).is_none())
}

impl DrivePart {
    pub(super) fn new(made: &Drive, marked: &BTreeSet<[Point; 2]>) -> DrivePart {
        let input = made.fed_between().into_iter().map(|pair| Taker::new(pair, made.rated, marked)).collect();
        DrivePart { made: made.clone(), input, broken: None, tripped: false, shut: None, stands: Stands::default() }
    }

    /// Whether it gives its phases, and which way they turn.
    pub(super) fn gives(&self) -> Option<bool> {
        self.stands.gives
    }

    /// Whether its ready contacts have moved.
    pub(super) fn is_ready(&self) -> bool {
        self.stands.fed && self.stands.is_safe && !self.tripped
    }

    /// Trips it: a person does, or it does by itself for `why`.
    pub(super) fn trip(&mut self, why: Option<What>) {
        (self.tripped, self.shut) = (true, why);
        (self.stands.gives, self.stands.speed) = (None, 0.0);
    }

    pub(super) fn reset(&mut self) {
        (self.tripped, self.shut) = (false, None);
    }

    /// The highest of the voltages it is fed with.
    pub(super) fn felt(&self, now: &Solution) -> Option<Felt> {
        self.input.iter().map(|taker| taker.felt(now)).max_by(|a, b| a.volts.size().total_cmp(&b.volts.size()))
    }

    fn feeds(&self, now: &Solution, figures: &Figures) -> impl Iterator<Item = bool> {
        self.input.iter().map(|taker| taker.feeds(now, figures.pull_in))
    }

    /// The speed it is set to, and whether its signal is there.
    fn is_set_to(&self, now: &Solution) -> (f64, bool) {
        let (signal, ends) = match &self.made.speed {
            DriveSpeed::Fixed(part) => return (*part, true),
            DriveSpeed::Signal { signal, ends } => (signal, *ends),
        };
        let Some(span) = Span::of_signal(signal) else { return (0.0, false) };
        let volts = across(now, ends);
        let dc = if volts.ac_size() >= CLEAR_VOLTS { 0.0 } else { volts.dc };
        let value = if carries(signal) == Some(Carries::Current) { dc / CURRENT_INPUT * 1000.0 } else { dc };
        if span.low < 0.0 {
            return ((value / span.high).clamp(-1.0, 1.0), true);
        }
        (((value - span.low) / (span.high - span.low)).clamp(0.0, 1.0), span.low <= 0.0 || value >= LOST_UNDER)
    }

    /// How much of its full speed it gains and loses in a millisecond.
    fn by_ms(&self, figures: &Figures) -> [f64; 2] {
        [self.made.up_ms, self.made.down_ms].map(|ms| 1.0 / f64::from(ms.unwrap_or(figures.run_up_ms).max(1)))
    }

    /// Lets the time pass. Whether anything of it changed that a way, a phase or a notice shows.
    pub(super) fn pass(&mut self, now: &Solution, figures: &Figures, ms: u32) -> bool {
        let (was, was_ready) = (self.stands, self.is_ready());
        let fed = self.broken.is_none() && !self.input.is_empty() && self.feeds(now, figures).all(|fed| fed);
        let is_safe = self.made.safe_stop.iter().all(|ends| is_on(now, figures, *ends));
        let enabled = self.made.enable.is_none_or(|ends| is_on(now, figures, ends));
        let is_stopped = !is_safe || self.tripped;
        let waits = self.made.enable.is_some() && enabled && (is_stopped || was.waits);
        let can_run = fed && !is_stopped;
        let runs = can_run && enabled && !waits;
        let backward = self.made.direction.is_some_and(|ends| is_on(now, figures, ends));
        let set = if runs { self.is_set_to(now).0 * if backward { -1.0 } else { 1.0 } } else { 0.0 };
        let speed = if can_run { self.nearer(was.speed, set, figures, ms) } else { 0.0 };
        let gives = (can_run && (runs || speed != 0.0)).then_some(if speed == 0.0 { set >= 0.0 && !(set == 0.0 && backward) } else { speed > 0.0 });
        self.stands = Stands { fed, is_safe, enabled, waits, speed, gives };
        was.gives != gives || was_ready != self.is_ready() || was.waits != waits
    }

    /// `speed` brought nearer to `set` by what it changes in `ms`, no further than to a stand when it is to turn the other way.
    fn nearer(&self, speed: f64, set: f64, figures: &Figures, ms: u32) -> f64 {
        let [up, down] = self.by_ms(figures).map(|by| by * f64::from(ms));
        let to = if speed * set < 0.0 { 0.0 } else { set };
        let step = if to.abs() > speed.abs() { up } else { down };
        let next = speed + (to - speed).clamp(-step, step);
        // The last step to a stand leaves a crumb of rounding.
        if next.abs() < 1e-9 { 0.0 } else { next }
    }

    pub(super) fn state(&self) -> State {
        if self.broken.is_some() {
            State::Broken
        } else if self.tripped {
            State::Tripped
        } else if let Some(forward) = self.stands.gives {
            State::Turning { forward, speed: self.stands.speed.abs() }
        } else {
            State::Off
        }
    }

    /// What is wrong with the test pulses that come to it at this moment.
    pub(super) fn wrong_pulses(&self, now: &Solution) -> Vec<What> {
        let switched = [(self.made.enable, PulseAt::Enable), (self.made.direction, PulseAt::Direction)];
        let stops = self.made.safe_stop.iter().map(|ends| (*ends, PulseAt::SafeStop));
        let all = stops.chain(switched.into_iter().filter_map(|(ends, at)| Some((ends?, at))));
        all.filter(|_| self.stands.fed).filter_map(|(ends, at)| wrong_pulse(now, ends, at)).collect()
    }

    pub(super) fn wrongs(&self, now: &Solution, figures: &Figures) -> Vec<What> {
        let mut out: Vec<What> = self.shut.clone().into_iter().chain(self.wrong_pulses(now)).collect();
        let fed = self.feeds(now, figures).filter(|fed| *fed).count();
        if self.broken.is_none() && fed > 0 && fed < self.input.len() {
            out.push(What::PhaseMissing);
        }
        if self.stands.waits && self.stands.is_safe && !self.tripped {
            out.push(What::WaitsForEnable);
        }
        if self.stands.gives.is_some() && !self.is_set_to(now).1 {
            out.push(What::SpeedLost);
        }
        out
    }

    fn drives(&self, figures: &Figures) -> Driven {
        let [up, down] = self.by_ms(figures);
        Driven { speed: self.stands.speed.abs(), by_ms: up.max(down) }
    }
}

impl Run {
    /// Of each device, what the drive says that it is on, if it is a motor on one. Empty when the circuit has no drive that gives anything.
    pub(super) fn driven(&self) -> Vec<Option<Driven>> {
        let mut phases: Vec<(usize, Driven)> = Vec::new();
        for (device, part) in self.circuit.devices.iter().zip(&self.parts) {
            if let (Some(Kind::Drive(made)), Standing::Drive(drive)) = (&device.kind, part)
                && drive.gives().is_some()
            {
                let nodes = made.output.iter().filter_map(|p| self.solution.node(*p));
                phases.extend(nodes.map(|node| (node, drive.drives(&self.figures))));
            }
        }
        if phases.is_empty() {
            return Vec::new();
        }
        let of = |p: &Point| self.solution.node(*p).and_then(|node| phases.iter().find(|(at, _)| *at == node)).map(|(_, driven)| *driven);
        let on = |kind: &Option<Kind>| {
            let Some(Kind::Load(load)) = kind else { return None };
            load.ends.iter().find_map(of).filter(|_| load.shows == Shows::Turns)
        };
        self.circuit.devices.iter().map(|device| on(&device.kind)).collect()
    }
}
