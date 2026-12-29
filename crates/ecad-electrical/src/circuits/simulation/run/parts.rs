//! How each device stands while a circuit is tried, and how it moves with time.

use super::super::model::{Breaker, Device, Figures, Hand, Kind, Load, Moves, Rated, Shows, Supply, Volts, Way};
use super::super::solve::Solution;
use super::coils::CoilPart;
use super::fed::{CardPart, FeedPart, SensorPart};
use super::felt::{Over, across, is_enough, over, too_little, wrong_sort};
use super::notices::{Trip, What};
use super::safety::SafetyPart;
use super::{Fault, Refused, State, Timing};

/// How many times its current a jammed motor draws.
const JAMMED: f64 = 6.0;
/// From this part of a whole turning field a motor knows which way to turn: 1 with three good phases, 0 with one missing.
const CLEAR_TURN: f64 = 0.5;

/// A device as it stands.
#[derive(Debug, Clone)]
pub(super) enum Standing {
    /// Nothing says what it is.
    Unknown,
    Joined,
    /// A disconnect, a switch worked by hand or a sensor that is a contact.
    Switch {
        on: bool,
    },
    /// A switch that turns.
    Turns {
        positions: u32,
        at: u32,
    },
    Sensor(SensorPart),
    Breaker(BreakerPart),
    Coil(CoilPart),
    Supply(SupplyPart),
    Load(LoadPart),
    Safety(SafetyPart),
    Card(CardPart),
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

/// What a load has at its points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fed {
    TooLittle,
    PhaseMissing,
    Enough { forward: bool },
}

impl Standing {
    /// The device as drawn: a breaker, a disconnect and a supply on, everything else at rest.
    pub(super) fn new(device: &Device) -> Standing {
        match &device.kind {
            None => Standing::Unknown,
            Some(Kind::Passthrough) => Standing::Joined,
            Some(Kind::Disconnect) => Standing::Switch { on: true },
            Some(Kind::Hand(Hand::SpringsBack | Hand::Stays) | Kind::Sensor) => Standing::Switch { on: false },
            Some(Kind::Hand(Hand::Turns { positions })) => Standing::Turns { positions: *positions, at: 0 },
            Some(Kind::FedSensor(feed)) => Standing::Sensor(SensorPart { feed: FeedPart::new(Some(*feed)), on: false }),
            Some(Kind::Breaker(made)) => Standing::Breaker(BreakerPart {
                made: *made,
                poles: device.ways.iter().enumerate().filter(|(_, w)| w.power).map(|(i, _)| i).collect(),
                switches: device.ways.iter().any(|w| w.moves == Moves::WithDevice),
                on: true,
                tripped: None,
                over_ms: 0,
            }),
            Some(Kind::Coil(made)) => Standing::Coil(CoilPart::holds(*made)),
            Some(Kind::Impulse(made)) => Standing::Coil(CoilPart::pulses(*made)),
            Some(Kind::Latching(made)) => Standing::Coil(CoilPart::latches(*made)),
            Some(Kind::Timer(made)) => Standing::Coil(CoilPart::times(*made)),
            Some(Kind::SafetyRelay(made)) => Standing::Safety(SafetyPart::new(*made)),
            Some(Kind::Card(made)) => Standing::Card(CardPart::new(made, &device.ways)),
            Some(Kind::Supply(made)) => {
                Standing::Supply(SupplyPart { made: made.clone(), lost: false, gives: false, shut: None, broken: None, over_ms: 0 })
            }
            Some(Kind::Load(made)) => Standing::Load(LoadPart { made: made.clone(), fault: None, broken: None, speed: 0.0 }),
        }
    }

    /// Whether a way of it is closed. One that it cannot move is as at rest.
    pub(super) fn closes(&self, way: &Way) -> bool {
        let moved = match (self, way.moves) {
            (Standing::Unknown, _) => return false,
            // Its output is electronics: dead, it gives nothing whichever way it is at rest.
            (Standing::Sensor(s), Moves::WithDevice) if !s.feed.is_fed() => return false,
            (Standing::Turns { at, .. }, Moves::InPositions(positions)) => return positions.has(*at),
            (_, Moves::WithDevice) => self.is_moved(),
            (_, Moves::OnTrip) => matches!(self, Standing::Breaker(b) if b.tripped.is_some()),
            (_, Moves::AfterItsTime) => match self {
                Standing::Coil(c) => c.is_timed(),
                Standing::Safety(s) => s.is_delayed_on(),
                Standing::Unknown
                | Standing::Joined
                | Standing::Switch { .. }
                | Standing::Turns { .. }
                | Standing::Sensor(_)
                | Standing::Breaker(_)
                | Standing::Supply(_)
                | Standing::Load(_)
                | Standing::Card(_) => false,
            },
            (_, Moves::Channel(channel)) => matches!(self, Standing::Card(c) if c.gives(channel)),
            (_, Moves::Never | Moves::InPositions(_)) => false,
        };
        way.closed_at_rest != moved
    }

    /// Whether the ways that move with it have moved.
    fn is_moved(&self) -> bool {
        match self {
            Standing::Switch { on } => *on,
            Standing::Sensor(s) => s.on,
            Standing::Breaker(b) => b.on,
            Standing::Coil(c) => c.pulled,
            Standing::Safety(s) => s.is_on(),
            Standing::Unknown | Standing::Joined | Standing::Turns { .. } | Standing::Supply(_) | Standing::Load(_) | Standing::Card(_) => false,
        }
    }

    /// Where it is fed, if it has electronics in it.
    fn feed(&self) -> Option<&FeedPart> {
        match self {
            Standing::Sensor(s) => Some(&s.feed),
            Standing::Safety(s) => Some(&s.feed),
            Standing::Card(c) => Some(&c.feed),
            Standing::Unknown
            | Standing::Joined
            | Standing::Switch { .. }
            | Standing::Turns { .. }
            | Standing::Breaker(_)
            | Standing::Coil(_)
            | Standing::Supply(_)
            | Standing::Load(_) => None,
        }
    }

    /// How far the time of a timer or of delayed outputs is, while it runs.
    pub(super) fn timing(&self, figures: &Figures) -> Option<Timing> {
        match self {
            Standing::Coil(c) => c.timing(figures),
            Standing::Safety(s) => s.timing(figures),
            Standing::Unknown
            | Standing::Joined
            | Standing::Switch { .. }
            | Standing::Turns { .. }
            | Standing::Sensor(_)
            | Standing::Breaker(_)
            | Standing::Supply(_)
            | Standing::Load(_)
            | Standing::Card(_) => None,
        }
    }

    /// Makes a fault in it.
    pub(super) fn fail(&mut self, fault: Fault) -> Result<(), Refused> {
        let of_a_coil = match fault {
            Fault::Welded | Fault::CoilStuck => true,
            Fault::Jammed | Fault::BurntOut => false,
        };
        match self {
            Standing::Coil(c) if of_a_coil => c.fault = Some(fault),
            Standing::Load(l) if !of_a_coil && !(fault == Fault::Jammed && l.made.shows == Shows::Lights) => l.fault = Some(fault),
            Standing::Unknown
            | Standing::Joined
            | Standing::Switch { .. }
            | Standing::Turns { .. }
            | Standing::Sensor(_)
            | Standing::Breaker(_)
            | Standing::Coil(_)
            | Standing::Supply(_)
            | Standing::Load(_)
            | Standing::Safety(_)
            | Standing::Card(_) => return Err(Refused::NotThisKind),
        }
        Ok(())
    }

    /// Makes it whole again.
    pub(super) fn mend(&mut self) -> Result<(), Refused> {
        match self {
            Standing::Coil(c) => (c.fault, c.broken) = (None, None),
            Standing::Load(l) => (l.fault, l.broken) = (None, None),
            Standing::Supply(s) => s.broken = None,
            Standing::Sensor(SensorPart { feed, .. }) => feed.mend(),
            Standing::Safety(s) => s.feed.mend(),
            Standing::Card(c) => c.feed.mend(),
            Standing::Unknown | Standing::Joined | Standing::Switch { .. } | Standing::Turns { .. } | Standing::Breaker(_) => {
                return Err(Refused::NotThisKind);
            }
        }
        Ok(())
    }

    /// How many times its rated current it takes at its voltage.
    pub(super) fn takes(&self) -> f64 {
        if self.feed().is_some_and(|feed| feed.broken().is_some()) {
            return 0.0;
        }
        match self {
            Standing::Coil(c) if c.broken.is_some() => 0.0,
            Standing::Load(l) if l.is_open() => 0.0,
            Standing::Load(l) if l.fault == Some(Fault::Jammed) && l.made.shows == Shows::Turns => JAMMED,
            Standing::Unknown
            | Standing::Joined
            | Standing::Switch { .. }
            | Standing::Turns { .. }
            | Standing::Sensor(_)
            | Standing::Breaker(_)
            | Standing::Coil(_)
            | Standing::Supply(_)
            | Standing::Load(_)
            | Standing::Safety(_)
            | Standing::Card(_) => 1.0,
        }
    }

    pub(super) fn state(&self, now: &Solution, figures: &Figures) -> State {
        let on_or_off = |on: bool| if on { State::On } else { State::Off };
        if self.feed().is_some_and(|feed| feed.broken().is_some()) {
            return State::Broken;
        }
        match self {
            Standing::Unknown => State::Unknown,
            Standing::Joined => State::Joined,
            Standing::Switch { on } => on_or_off(*on),
            Standing::Turns { at, .. } => State::At { position: *at },
            Standing::Sensor(s) => on_or_off(s.on && s.feed.is_fed()),
            Standing::Safety(s) => s.state(),
            Standing::Card(c) => on_or_off(c.feed.is_fed()),
            Standing::Breaker(b) if b.tripped.is_some() => State::Tripped,
            Standing::Breaker(b) => on_or_off(b.on),
            Standing::Coil(c) if c.broken.is_some() => State::Broken,
            Standing::Coil(c) if c.pulled => State::PulledIn,
            Standing::Coil(_) => State::Off,
            Standing::Supply(s) if s.broken.is_some() => State::Broken,
            Standing::Supply(s) if s.shut.is_some() => State::Tripped,
            Standing::Supply(s) => on_or_off(s.gives),
            Standing::Load(l) if l.is_open() => State::Broken,
            Standing::Load(l) if l.fault == Some(Fault::Jammed) => State::Jammed,
            Standing::Load(l) => match (l.made.shows, l.fed(now, figures)) {
                (Shows::Turns, _) if l.speed != 0.0 => State::Turning { forward: l.speed > 0.0, speed: l.speed.abs() },
                (Shows::Turns, Fed::Enough { forward }) => State::Turning { forward, speed: 0.0 },
                (Shows::Lights, Fed::Enough { .. }) => State::Lit,
                (Shows::Works, Fed::Enough { .. }) => State::Working,
                (Shows::Turns | Shows::Lights | Shows::Works, Fed::TooLittle | Fed::PhaseMissing) => State::Off,
            },
        }
    }

    /// Lets the time pass. Whether something moved, or came or went, that shows.
    pub(super) fn pass(&mut self, device: usize, now: &Solution, figures: &Figures, ms: u32, at_ms: u64) -> bool {
        match self {
            Standing::Coil(c) => c.pass(now, figures, ms, at_ms),
            Standing::Load(l) => {
                l.pass(now, figures, ms);
                false
            }
            Standing::Breaker(b) => {
                let over = b.may_trip() && b.made.rated.is_some_and(|rated| b.amps(device, now) > figures.holds * rated);
                b.over_ms = if over { b.over_ms.saturating_add(ms) } else { 0 };
                false
            }
            Standing::Supply(s) => {
                let over = s.gives && s.made.output_amps.is_some_and(|rated| now.drawn(device).amps > figures.holds * rated);
                s.over_ms = if over { s.over_ms.saturating_add(ms) } else { 0 };
                false
            }
            Standing::Sensor(s) => s.feed.pass(now, figures),
            Standing::Safety(s) => s.pass(now, figures, ms),
            Standing::Card(c) => c.pass(now, figures),
            Standing::Unknown | Standing::Joined | Standing::Switch { .. } | Standing::Turns { .. } => false,
        }
    }

    /// How many times its rating it has carried for too long: its time is over.
    pub(super) fn is_due(&self, device: usize, now: &Solution, figures: &Figures) -> Option<f64> {
        let (over_ms, amps, rated) = match self {
            Standing::Breaker(b) => (b.over_ms, b.amps(device, now), b.made.rated?),
            Standing::Supply(s) => (s.over_ms, now.drawn(device).amps, s.made.output_amps?),
            Standing::Unknown
            | Standing::Joined
            | Standing::Switch { .. }
            | Standing::Turns { .. }
            | Standing::Sensor(_)
            | Standing::Coil(_)
            | Standing::Load(_)
            | Standing::Safety(_)
            | Standing::Card(_) => return None,
        };
        (over_ms > 0 && over_ms >= figures.trips_ms).then(|| amps / rated)
    }

    /// It has carried too much for too long, and opens.
    pub(super) fn trip_after_its_time(&mut self, device: usize, now: &Solution) {
        match self {
            Standing::Breaker(b) => {
                if let Some(rated) = b.made.rated {
                    b.trip(Tripped::ByItself(Trip::AfterItsTime { amps: b.amps(device, now), rated }));
                }
            }
            Standing::Supply(s) => {
                if let Some(rated) = s.made.output_amps {
                    s.shut(What::Overloaded { amps: now.drawn(device).amps, rated });
                }
            }
            Standing::Unknown
            | Standing::Joined
            | Standing::Switch { .. }
            | Standing::Turns { .. }
            | Standing::Sensor(_)
            | Standing::Coil(_)
            | Standing::Load(_)
            | Standing::Safety(_)
            | Standing::Card(_) => {}
        }
    }

    /// Its time over the rating begins again.
    pub(super) fn starts_anew(&mut self) {
        match self {
            Standing::Breaker(b) => b.over_ms = 0,
            Standing::Supply(s) => s.over_ms = 0,
            Standing::Unknown
            | Standing::Joined
            | Standing::Switch { .. }
            | Standing::Turns { .. }
            | Standing::Sensor(_)
            | Standing::Coil(_)
            | Standing::Load(_)
            | Standing::Safety(_)
            | Standing::Card(_) => {}
        }
    }

    /// Breaks it when a voltage of it is far too high. Whether it broke.
    pub(super) fn breaks(&mut self, now: &Solution, figures: &Figures) -> bool {
        let voltages = self.voltages(now).into_iter().chain(self.readings(now));
        let Some(over) = voltages.filter_map(|(volts, rated)| over(volts, rated.volts, figures.breaks)).next() else { return false };
        let broken = match self {
            Standing::Coil(c) => &mut c.broken,
            Standing::Supply(s) => &mut s.broken,
            Standing::Load(l) if l.is_open() => return false,
            Standing::Load(l) => &mut l.broken,
            Standing::Sensor(SensorPart { feed, .. }) | Standing::Safety(SafetyPart { feed, .. }) | Standing::Card(CardPart { feed, .. }) => {
                let breaks = feed.broken().is_none();
                if breaks {
                    feed.breaks(over);
                }
                return breaks;
            }
            Standing::Unknown | Standing::Joined | Standing::Switch { .. } | Standing::Turns { .. } | Standing::Breaker(_) => return false,
        };
        let breaks = broken.is_none();
        if breaks {
            *broken = Some(over);
        }
        breaks
    }

    /// Each voltage it works from, the highest of a load over three phases, and what it is made for.
    fn voltages(&self, now: &Solution) -> Vec<(Volts, Rated)> {
        match self {
            Standing::Coil(c) => c.voltages(now),
            // A supply that gives AC takes its angle from its input, so DC there is of no use to it.
            Standing::Supply(s) => {
                let dc = if s.made.output_dc { None } else { Some(false) };
                vec![(across(now, s.made.input), Rated { volts: s.made.input_volts, dc, amps: None })]
            }
            Standing::Load(l) => vec![(l.highest(now), l.rated())],
            Standing::Sensor(_) | Standing::Safety(_) | Standing::Card(_) => self.feed().and_then(|feed| feed.voltage(now)).into_iter().collect(),
            Standing::Unknown | Standing::Joined | Standing::Switch { .. } | Standing::Turns { .. } | Standing::Breaker(_) => Vec::new(),
        }
    }

    /// Each voltage it only reads, where a low one is nothing wrong.
    fn readings(&self, now: &Solution) -> Vec<(Volts, Rated)> {
        if let Standing::Card(c) = self { c.readings(now) } else { Vec::new() }
    }

    /// What is wrong with it, each sort of thing once.
    pub(super) fn wrongs(&self, now: &Solution, figures: &Figures) -> Vec<What> {
        let mut out = Vec::new();
        let broken = match self {
            Standing::Breaker(b) => {
                if let Some(Tripped::ByItself(trip)) = b.tripped {
                    out.push(What::Tripped(trip));
                }
                None
            }
            Standing::Coil(c) => {
                if c.chatters() {
                    out.push(What::Chatters);
                }
                c.broken
            }
            Standing::Supply(s) => {
                out.extend(s.shut);
                s.broken
            }
            Standing::Load(l) => {
                if !l.is_open() && l.fed(now, figures) == Fed::PhaseMissing {
                    out.push(What::PhaseMissing);
                }
                l.broken
            }
            Standing::Safety(s) => {
                out.extend(s.wrongs());
                s.feed.broken()
            }
            Standing::Card(c) => {
                out.extend(c.unclear(now, figures));
                c.feed.broken()
            }
            Standing::Sensor(s) => s.feed.broken(),
            Standing::Unknown | Standing::Joined | Standing::Switch { .. } | Standing::Turns { .. } => None,
        };
        let mut say = |what: What| {
            if !out.iter().any(|said| said.is_like(&what)) {
                out.push(what);
            }
        };
        if let Some(Over { volts, rated }) = broken {
            say(What::Broken { volts, rated });
        }
        let works = self.voltages(now).into_iter().map(|v| (v, true));
        for ((volts, rated), works) in works.chain(self.readings(now).into_iter().map(|v| (v, false))) {
            if broken.is_none()
                && let Some(Over { volts, rated }) = over(volts, rated.volts, figures.too_high)
            {
                say(What::TooHigh { volts, rated });
            }
            if let Some(needs_dc) = wrong_sort(volts, rated.dc) {
                say(What::WrongSort { needs_dc });
            } else if works
                && broken.is_none()
                && let Some(Over { volts, rated }) = too_little(volts, rated.volts, figures.pull_in)
            {
                say(What::TooLow { volts, rated });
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
