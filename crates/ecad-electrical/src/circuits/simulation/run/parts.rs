//! How each device stands while a circuit is tried, and how it moves with time.

use std::collections::VecDeque;

use super::super::model::{Breaker, Coil, Device, Figures, Kind, Load, Moves, Point, Rated, Shows, Supply, Volts, Way};
use super::super::solve::{CLEAR_VOLTS, Solution};
use super::notices::{Trip, What};
use super::{Fault, Refused, State};

/// How many times its current a jammed motor draws.
const JAMMED: f64 = 6.0;
/// A coil chatters when it moves more often than this in [`CHATTER_MS`].
const CHATTER_MOVES: usize = 10;
const CHATTER_MS: u64 = 1_000;
/// From this part of a whole turning field a motor knows which way to turn: 1 with three good phases, 0 with one missing.
const CLEAR_TURN: f64 = 0.5;

/// A device as it stands.
#[derive(Debug, Clone)]
pub(super) enum Part {
    /// Nothing says what it is.
    Unknown,
    Joined,
    /// A disconnect, a switch worked by hand or a sensor.
    Switch {
        on: bool,
    },
    Breaker(BreakerPart),
    Coil(CoilPart),
    Supply(SupplyPart),
    Load(LoadPart),
}

#[derive(Debug, Clone)]
pub(super) struct BreakerPart {
    pub(super) made: Breaker,
    /// Its main poles, by their place among its ways.
    poles: Vec<usize>,
    /// It has ways that move with it. An overload relay has none, and stays on.
    pub(super) switches: bool,
    pub(super) on: bool,
    pub(super) tripped: Option<Tripped>,
    /// How long it has carried too much, without a pause.
    over_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Tripped {
    ByHand,
    ByItself(Trip),
}

#[derive(Debug, Clone)]
pub(super) struct CoilPart {
    made: Coil,
    pulled: bool,
    /// How long its voltage has asked for the other position, without a pause.
    asked_ms: u32,
    fault: Option<Fault>,
    broken: Option<Over>,
    /// When it moved, in the last second.
    moved_at: VecDeque<u64>,
}

#[derive(Debug, Clone)]
pub(super) struct SupplyPart {
    made: Supply,
    /// Taken away by a person.
    pub(super) lost: bool,
    pub(super) gives: bool,
    pub(super) shut: Option<What>,
    broken: Option<Over>,
    over_ms: u32,
}

#[derive(Debug, Clone)]
pub(super) struct LoadPart {
    made: Load,
    fault: Option<Fault>,
    broken: Option<Over>,
    /// Of a motor: from -1, full speed backward, to 1, full speed forward.
    speed: f64,
}

/// A voltage and what the device is made for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Over {
    volts: f64,
    rated: f64,
}

/// What a load has at its points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fed {
    TooLittle,
    PhaseMissing,
    Enough { forward: bool },
}

impl Part {
    /// The device as drawn: a breaker, a disconnect and a supply on, everything else at rest.
    pub(super) fn new(device: &Device) -> Part {
        match &device.kind {
            None => Part::Unknown,
            Some(Kind::Passthrough) => Part::Joined,
            Some(Kind::Disconnect) => Part::Switch { on: true },
            Some(Kind::Hand(_) | Kind::Sensor) => Part::Switch { on: false },
            Some(Kind::Breaker(made)) => Part::Breaker(BreakerPart {
                made: *made,
                poles: device.ways.iter().enumerate().filter(|(_, w)| w.power).map(|(i, _)| i).collect(),
                switches: device.ways.iter().any(|w| w.moves == Moves::WithDevice),
                on: true,
                tripped: None,
                over_ms: 0,
            }),
            Some(Kind::Coil(made)) => {
                Part::Coil(CoilPart { made: *made, pulled: false, asked_ms: 0, fault: None, broken: None, moved_at: VecDeque::new() })
            }
            Some(Kind::Supply(made)) => {
                Part::Supply(SupplyPart { made: made.clone(), lost: false, gives: false, shut: None, broken: None, over_ms: 0 })
            }
            Some(Kind::Load(made)) => Part::Load(LoadPart { made: made.clone(), fault: None, broken: None, speed: 0.0 }),
        }
    }

    /// Whether a way of it is closed.
    pub(super) fn closes(&self, way: &Way) -> bool {
        let (moved, tripped) = match self {
            Part::Unknown => return false,
            Part::Joined | Part::Supply(_) | Part::Load(_) => (false, false),
            Part::Switch { on } => (*on, false),
            Part::Breaker(b) => (b.on, b.tripped.is_some()),
            Part::Coil(c) => (c.pulled, false),
        };
        match way.moves {
            Moves::WithDevice => way.closed_at_rest != moved,
            Moves::OnTrip => way.closed_at_rest != tripped,
            Moves::Never => way.closed_at_rest,
        }
    }

    /// Makes a fault in it.
    pub(super) fn fail(&mut self, fault: Fault) -> Result<(), Refused> {
        let of_a_coil = match fault {
            Fault::Welded | Fault::CoilStuck => true,
            Fault::Jammed | Fault::BurntOut => false,
        };
        match self {
            Part::Coil(c) if of_a_coil => c.fault = Some(fault),
            Part::Load(l) if !of_a_coil && !(fault == Fault::Jammed && l.made.shows == Shows::Lights) => l.fault = Some(fault),
            Part::Unknown | Part::Joined | Part::Switch { .. } | Part::Breaker(_) | Part::Coil(_) | Part::Supply(_) | Part::Load(_) => {
                return Err(Refused::NotThisKind);
            }
        }
        Ok(())
    }

    /// Makes it whole again.
    pub(super) fn mend(&mut self) -> Result<(), Refused> {
        match self {
            Part::Coil(c) => (c.fault, c.broken) = (None, None),
            Part::Load(l) => (l.fault, l.broken) = (None, None),
            Part::Supply(s) => s.broken = None,
            Part::Unknown | Part::Joined | Part::Switch { .. } | Part::Breaker(_) => return Err(Refused::NotThisKind),
        }
        Ok(())
    }

    /// How many times its rated current it takes at its voltage.
    pub(super) fn takes(&self) -> f64 {
        match self {
            Part::Coil(c) if c.broken.is_some() => 0.0,
            Part::Load(l) if l.is_open() => 0.0,
            Part::Load(l) if l.fault == Some(Fault::Jammed) && l.made.shows == Shows::Turns => JAMMED,
            Part::Unknown | Part::Joined | Part::Switch { .. } | Part::Breaker(_) | Part::Coil(_) | Part::Supply(_) | Part::Load(_) => 1.0,
        }
    }

    pub(super) fn state(&self, now: &Solution, figures: &Figures) -> State {
        let on_or_off = |on: bool| if on { State::On } else { State::Off };
        match self {
            Part::Unknown => State::Unknown,
            Part::Joined => State::Joined,
            Part::Switch { on } => on_or_off(*on),
            Part::Breaker(b) if b.tripped.is_some() => State::Tripped,
            Part::Breaker(b) => on_or_off(b.on),
            Part::Coil(c) if c.broken.is_some() => State::Broken,
            Part::Coil(c) if c.pulled => State::PulledIn,
            Part::Coil(_) => State::Off,
            Part::Supply(s) if s.broken.is_some() => State::Broken,
            Part::Supply(s) if s.shut.is_some() => State::Tripped,
            Part::Supply(s) => on_or_off(s.gives),
            Part::Load(l) if l.is_open() => State::Broken,
            Part::Load(l) if l.fault == Some(Fault::Jammed) => State::Jammed,
            Part::Load(l) => match (l.made.shows, l.fed(now, figures)) {
                (Shows::Turns, _) if l.speed != 0.0 => State::Turning { forward: l.speed > 0.0, speed: l.speed.abs() },
                (Shows::Turns, Fed::Enough { forward }) => State::Turning { forward, speed: 0.0 },
                (Shows::Lights, Fed::Enough { .. }) => State::Lit,
                (Shows::Works, Fed::Enough { .. }) => State::Working,
                (Shows::Turns | Shows::Lights | Shows::Works, Fed::TooLittle | Fed::PhaseMissing) => State::Off,
            },
        }
    }

    /// Lets the time pass. Whether a way moved.
    pub(super) fn pass(&mut self, device: usize, now: &Solution, figures: &Figures, ms: u32, at_ms: u64) -> bool {
        match self {
            Part::Coil(c) => c.pass(now, figures, ms, at_ms),
            Part::Load(l) => {
                l.pass(now, figures, ms);
                false
            }
            Part::Breaker(b) => {
                let over = b.may_trip() && b.made.rated.is_some_and(|rated| b.amps(device, now) > figures.holds * rated);
                b.over_ms = if over { b.over_ms.saturating_add(ms) } else { 0 };
                false
            }
            Part::Supply(s) => {
                let over = s.gives && s.made.output_amps.is_some_and(|rated| now.drawn(device).amps > figures.holds * rated);
                s.over_ms = if over { s.over_ms.saturating_add(ms) } else { 0 };
                false
            }
            Part::Unknown | Part::Joined | Part::Switch { .. } => false,
        }
    }

    /// How many times its rating it has carried for too long: its time is over.
    pub(super) fn is_due(&self, device: usize, now: &Solution, figures: &Figures) -> Option<f64> {
        let (over_ms, amps, rated) = match self {
            Part::Breaker(b) => (b.over_ms, b.amps(device, now), b.made.rated?),
            Part::Supply(s) => (s.over_ms, now.drawn(device).amps, s.made.output_amps?),
            Part::Unknown | Part::Joined | Part::Switch { .. } | Part::Coil(_) | Part::Load(_) => return None,
        };
        (over_ms > 0 && over_ms >= figures.trips_ms).then(|| amps / rated)
    }

    /// It has carried too much for too long, and opens.
    pub(super) fn trip_after_its_time(&mut self, device: usize, now: &Solution) {
        match self {
            Part::Breaker(b) => {
                if let Some(rated) = b.made.rated {
                    b.trip(Tripped::ByItself(Trip::AfterItsTime { amps: b.amps(device, now), rated }));
                }
            }
            Part::Supply(s) => {
                if let Some(rated) = s.made.output_amps {
                    s.shut(What::Overloaded { amps: now.drawn(device).amps, rated });
                }
            }
            Part::Unknown | Part::Joined | Part::Switch { .. } | Part::Coil(_) | Part::Load(_) => {}
        }
    }

    /// Its time over the rating begins again.
    pub(super) fn starts_anew(&mut self) {
        match self {
            Part::Breaker(b) => b.over_ms = 0,
            Part::Supply(s) => s.over_ms = 0,
            Part::Unknown | Part::Joined | Part::Switch { .. } | Part::Coil(_) | Part::Load(_) => {}
        }
    }

    /// Breaks it when its voltage is far too high. Whether it broke.
    pub(super) fn breaks(&mut self, now: &Solution, figures: &Figures) -> bool {
        let Some((volts, rated)) = self.voltage(now) else { return false };
        let Some(over) = over(volts, rated.volts, figures.breaks) else { return false };
        let broken = match self {
            Part::Coil(c) => &mut c.broken,
            Part::Supply(s) => &mut s.broken,
            Part::Load(l) if l.is_open() => return false,
            Part::Load(l) => &mut l.broken,
            Part::Unknown | Part::Joined | Part::Switch { .. } | Part::Breaker(_) => return false,
        };
        let breaks = broken.is_none();
        if breaks {
            *broken = Some(over);
        }
        breaks
    }

    /// The highest voltage at its points, and what it is made for.
    fn voltage(&self, now: &Solution) -> Option<(Volts, Rated)> {
        match self {
            Part::Coil(c) => Some((across(now, c.made.ends), c.made.rated)),
            // A supply that gives AC takes its angle from its input, so DC there is of no use to it.
            Part::Supply(s) => {
                let dc = if s.made.output_dc { None } else { Some(false) };
                Some((across(now, s.made.input), Rated { volts: s.made.input_volts, dc, amps: None }))
            }
            Part::Load(l) => Some((l.highest(now), l.rated())),
            Part::Unknown | Part::Joined | Part::Switch { .. } | Part::Breaker(_) => None,
        }
    }

    /// What is wrong with it.
    pub(super) fn wrongs(&self, now: &Solution, figures: &Figures) -> Vec<What> {
        let mut out = Vec::new();
        let broken = match self {
            Part::Breaker(b) => {
                if let Some(Tripped::ByItself(trip)) = b.tripped {
                    out.push(What::Tripped(trip));
                }
                None
            }
            Part::Coil(c) => {
                if c.chatters() {
                    out.push(What::Chatters);
                }
                c.broken
            }
            Part::Supply(s) => {
                out.extend(s.shut);
                s.broken
            }
            Part::Load(l) => {
                if !l.is_open() && l.fed(now, figures) == Fed::PhaseMissing {
                    out.push(What::PhaseMissing);
                }
                l.broken
            }
            Part::Unknown | Part::Joined | Part::Switch { .. } => None,
        };
        if let Some(Over { volts, rated }) = broken {
            out.push(What::Broken { volts, rated });
        }
        if let Some((volts, rated)) = self.voltage(now) {
            if broken.is_none()
                && let Some(Over { volts, rated }) = over(volts, rated.volts, figures.too_high)
            {
                out.push(What::TooHigh { volts, rated });
            }
            if let Some(needs_dc) = wrong_sort(volts, rated.dc) {
                out.push(What::WrongSort { needs_dc });
            } else if broken.is_none()
                && let Some(Over { volts, rated }) = too_little(volts, rated.volts, figures.pull_in)
            {
                out.push(What::TooLow { volts, rated });
            }
        }
        out
    }
}

impl BreakerPart {
    /// What it carries, in the pole that carries most.
    pub(super) fn amps(&self, device: usize, now: &Solution) -> f64 {
        self.poles.iter().map(|w| now.way(device, *w).amps()).fold(0.0, f64::max)
    }

    pub(super) fn may_trip(&self) -> bool {
        self.on && self.tripped.is_none()
    }

    pub(super) fn trip(&mut self, why: Tripped) {
        self.tripped = Some(why);
        self.on = !self.switches;
        self.over_ms = 0;
    }
}

impl CoilPart {
    fn pass(&mut self, now: &Solution, figures: &Figures, ms: u32, at_ms: u64) -> bool {
        while self.moved_at.front().is_some_and(|t| t + CHATTER_MS <= at_ms) {
            self.moved_at.pop_front();
        }
        if self.wants(now, figures) == self.pulled {
            self.asked_ms = 0;
            return false;
        }
        self.asked_ms = self.asked_ms.saturating_add(ms);
        let needs = if self.pulled { figures.let_go_ms } else { figures.pull_in_ms };
        if self.asked_ms < needs {
            return false;
        }
        self.asked_ms = 0;
        self.pulled = !self.pulled;
        self.moved_at.push_back(at_ms);
        true
    }

    /// Whether it is to be pulled in.
    fn wants(&self, now: &Solution, figures: &Figures) -> bool {
        match self.fault {
            Some(Fault::CoilStuck) => return self.pulled,
            Some(Fault::Welded) if self.pulled => return true,
            Some(Fault::Welded | Fault::Jammed | Fault::BurntOut) | None => {}
        }
        let volts = across(now, self.made.ends);
        let part = if self.pulled { figures.let_go } else { figures.pull_in };
        self.broken.is_none() && wrong_sort(volts, self.made.rated.dc).is_none() && is_enough(volts, self.made.rated.volts, part)
    }

    fn chatters(&self) -> bool {
        self.moved_at.len() > CHATTER_MOVES
    }
}

impl SupplyPart {
    /// Whether it can give its output from what it has at its input.
    pub(super) fn is_fed(&self, now: &Solution, figures: &Figures) -> bool {
        let volts = across(now, self.made.input);
        let good_sort = self.made.output_dc || wrong_sort(volts, Some(false)).is_none();
        let whole = !self.lost && self.shut.is_none() && self.broken.is_none();
        whole && good_sort && is_enough(volts, self.made.input_volts, figures.pull_in)
    }

    pub(super) fn shut(&mut self, why: What) {
        self.shut = Some(why);
        self.gives = false;
        self.over_ms = 0;
    }
}

impl LoadPart {
    fn is_open(&self) -> bool {
        self.broken.is_some() || self.fault == Some(Fault::BurntOut)
    }

    /// What it is made for. Three phases are always AC.
    fn rated(&self) -> Rated {
        let dc = if self.made.ends.len() == 3 { Some(false) } else { self.made.rated.dc };
        Rated { dc, ..self.made.rated }
    }

    /// The volts between each two of its points.
    fn pairs(&self, now: &Solution) -> Vec<Volts> {
        match self.made.ends[..] {
            [a, b] => vec![across(now, [a, b])],
            [u, v, w] => vec![across(now, [u, v]), across(now, [v, w]), across(now, [w, u])],
            _ => Vec::new(),
        }
    }

    fn highest(&self, now: &Solution) -> Volts {
        self.pairs(now).into_iter().max_by(|a, b| a.size().total_cmp(&b.size())).unwrap_or_default()
    }

    fn fed(&self, now: &Solution, figures: &Figures) -> Fed {
        let rated = self.rated();
        let enough = |v: &Volts| is_enough(*v, rated.volts, figures.pull_in);
        let highest = self.highest(now);
        if !enough(&highest) || wrong_sort(highest, rated.dc).is_some() {
            return Fed::TooLittle;
        }
        match self.pairs(now)[..] {
            [volts] => Fed::Enough { forward: volts.dc >= 0.0 || volts.ac_size() > volts.dc.abs() },
            [uv, vw, wu] => {
                let turn = turn([uv, vw, wu]);
                if turn.abs() < CLEAR_TURN {
                    Fed::PhaseMissing
                } else if [uv, vw, wu].iter().all(enough) {
                    Fed::Enough { forward: turn > 0.0 }
                } else {
                    Fed::TooLittle
                }
            }
            _ => Fed::TooLittle,
        }
    }

    /// A motor runs up while it is fed, and down while it is not; to turn the other way it comes to a stand first.
    fn pass(&mut self, now: &Solution, figures: &Figures, ms: u32) {
        if self.made.shows != Shows::Turns {
            return;
        }
        if self.fault == Some(Fault::Jammed) {
            self.speed = 0.0;
            return;
        }
        let wants = match self.fed(now, figures) {
            Fed::Enough { forward } if !self.is_open() => {
                if forward {
                    1.0
                } else {
                    -1.0
                }
            }
            Fed::Enough { .. } | Fed::TooLittle | Fed::PhaseMissing => 0.0,
        };
        let step = f64::from(ms) / f64::from(figures.run_up_ms.max(1));
        let next = self.speed + (wants - self.speed).clamp(-step, step);
        // The last step to a stand leaves a crumb of rounding.
        self.speed = if next.abs() < 1e-9 { 0.0 } else { next };
    }
}

/// How clearly three voltages turn, and which way: 1 with U before V before W, -1 the other way round, 0 with a phase missing.
fn turn([uv, vw, wu]: [Volts; 3]) -> f64 {
    let squares: f64 = [uv, vw, wu].iter().map(|v| v.ac_size().powi(2)).sum();
    if squares <= 0.0 {
        return 0.0;
    }
    2.0 * 3.0_f64.sqrt() * (uv.ac[0] * vw.ac[1] - uv.ac[1] * vw.ac[0]) / squares
}

/// The volts between two points; none when nothing joins them.
fn across(now: &Solution, ends: [Point; 2]) -> Volts {
    now.between(ends[0], ends[1]).unwrap_or_default()
}

/// Whether a voltage is at least `part` of what is needed; any clear one, when that is not known.
fn is_enough(volts: Volts, rated: Option<f64>, part: f64) -> bool {
    let size = volts.size();
    size >= CLEAR_VOLTS && rated.is_none_or(|rated| size >= part * rated)
}

/// The voltage, when it is over `part` of what the device is made for.
fn over(volts: Volts, rated: Option<f64>, part: f64) -> Option<Over> {
    let (volts, rated) = (volts.size(), rated?);
    (volts >= CLEAR_VOLTS && volts > part * rated).then_some(Over { volts, rated })
}

/// The voltage, when there is a clear one but under `part` of what the device is made for.
fn too_little(volts: Volts, rated: Option<f64>, part: f64) -> Option<Over> {
    let (volts, rated) = (volts.size(), rated?);
    (volts >= CLEAR_VOLTS && volts < part * rated).then_some(Over { volts, rated })
}

/// Whether there is a voltage of the wrong sort: `Some(true)` when DC is needed and it is AC.
fn wrong_sort(volts: Volts, needs_dc: Option<bool>) -> Option<bool> {
    let is_dc = volts.dc.abs() > volts.ac_size();
    needs_dc.filter(|needs| volts.size() >= CLEAR_VOLTS && *needs != is_dc)
}
