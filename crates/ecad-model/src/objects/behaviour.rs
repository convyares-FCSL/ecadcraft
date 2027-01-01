//! What a thing does in a circuit: its kind, what its points are for, its contacts and poles, its figures and its states.
//!
//! # Semantics
//! - **A symbol** says it as a [`Behaviour`]: the main function of its device, and any [further ones](Functions::further), as the
//!   lamp in a push button. Points are named by their key in the symbol, never by their label.
//! - **A part and a device** say it as a [`Said`]: a kind and figures, with no points and no contacts, as those are the symbol's.
//! - What holds is the device's, then its part's, then its symbol's, each value by itself.
//! - A kind that is left out is one nobody has said. That is not [`FunctionKind::Passthrough`], which is always written.
//! - **A figure stands in one place.** One that the stored type has a field for, as a coil's voltage, is typed there and refused
//!   here ([`Figures::typed_elsewhere`]).
//! - [`SymbolStates`] are what a symbol can be drawn in. A graphic itself says in which it is hidden ([`Graphic::hidden_in`]).
//! - Everything is left out of the file while it is empty.
//!
//! This module excludes trying a circuit (`ecad-simulation`), which also says what each kind cannot do without.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::{BTreeMap, BTreeSet};

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

use crate::Primitive;
use crate::geometry::point::PointKey;
use crate::geometry::units::{Amps, Current, MilliAmps, Percent, RatedVoltage, Watts};
use crate::naming::text::Text;
use crate::naming::words::Word;
use crate::objects::devices::{DeviceType, MotorKind, Operator, PoleKind, PowerSupply, Protection, TripCurve};
use crate::objects::plc::{AnalogSignal, Signal};
use crate::objects::signal_range::SignalRange;

/// The key of a further function of a device (`lamp`).
pub type FunctionKey = Text<32>;
/// The key of a state of a symbol (`on`).
pub type StateKey = Text<32>;
/// The name of a position of a switch (`1`, `Auto`).
pub type PositionName = Text<12>;
/// The name of a state of a symbol, as a person reads it.
pub type StateName = Text<64>;

/// The fewest positions of a switch that turns.
pub const FEWEST_POSITIONS: u32 = 2;
/// The most positions of a switch that turns.
pub const MOST_POSITIONS: u32 = 64;
/// Most further functions of one device.
pub const MAX_FURTHER: usize = 32;
/// Most contacts and poles of one function.
pub const MAX_WAYS: usize = 256;
/// Most states of one symbol.
pub const MAX_STATES: usize = 64;

crate::word_enum! {
    /// What a function of a device is in a circuit.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum FunctionKind {
        /// It joins its points, always.
        Passthrough,
        /// It is opened and closed by hand and never trips.
        Disconnect,
        /// It opens by itself on too much current, and is switched on again.
        Breaker,
        Fuse,
        /// Its main poles stay joined: it moves only its trip contacts.
        OverloadRelay,
        /// It trips on a click, never by itself.
        ResidualCurrentDevice,
        /// It springs back when it is let go.
        Button,
        /// It stays until it is worked again: a selector of two positions, an emergency stop.
        Switch,
        /// It turns through positions.
        Selector,
        /// A sensor with contacts.
        Sensor,
        /// A sensor with a supply and a switched output.
        SwitchedSensor,
        /// A sensor that gives a value.
        Transmitter,
        /// A coil with contacts.
        Relay,
        LatchingRelay,
        /// It changes over each time its coil comes on.
        PulseRelay,
        Timer,
        SafetyRelay,
        PowerSupply,
        Lamp,
        Motor,
        /// Anything else that draws a current: a valve, a heater, a buzzer.
        Load,
        /// A frequency converter; with no speed to set a soft starter.
        Drive,
        /// A coil that trips the breaker it is in when it has its voltage.
        ShuntRelease,
        /// A coil that trips the breaker it is in when it loses its voltage.
        UndervoltageRelease,
    }
}

impl FunctionKind {
    /// It as a person reads it.
    pub fn name(self) -> &'static str {
        match self {
            FunctionKind::Passthrough => "Passthrough",
            FunctionKind::Disconnect => "Disconnect",
            FunctionKind::Breaker => "Breaker",
            FunctionKind::Fuse => "Fuse",
            FunctionKind::OverloadRelay => "Overload relay",
            FunctionKind::ResidualCurrentDevice => "Residual current device",
            FunctionKind::Button => "Push button",
            FunctionKind::Switch => "Switch or emergency stop",
            FunctionKind::Selector => "Selector with positions",
            FunctionKind::Sensor => "Sensor with a contact",
            FunctionKind::SwitchedSensor => "Sensor with a supply",
            FunctionKind::Transmitter => "Sensor with a value",
            FunctionKind::Relay => "Coil with contacts",
            FunctionKind::LatchingRelay => "Latching relay",
            FunctionKind::PulseRelay => "Pulse relay",
            FunctionKind::Timer => "Timer",
            FunctionKind::SafetyRelay => "Safety relay",
            FunctionKind::PowerSupply => "Power supply",
            FunctionKind::Lamp => "Lamp",
            FunctionKind::Motor => "Motor",
            FunctionKind::Load => "Other load",
            FunctionKind::Drive => "Drive or soft starter",
            FunctionKind::ShuntRelease => "Shunt release",
            FunctionKind::UndervoltageRelease => "Undervoltage release",
        }
    }
}

crate::word_enum! {
    /// What some points of a function are for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PointUse {
        /// The coil that moves the contacts.
        Coil,
        /// Of two coils, the one that sets.
        Set,
        /// Of two coils, the one that resets; of a safety relay, what its reset button joins.
        Reset,
        /// Where the electronics are fed.
        Supply,
        /// Where a power supply or a drive is fed.
        Input,
        /// Where a power supply gives its voltage, a sensor its signal, or a drive its three phases.
        Output,
        /// The feedback loop.
        Feedback,
        /// What a load lies between, or all the points of a thermometer.
        Points,
        /// What enables a drive.
        Enable,
        /// The signal a drive has its speed from.
        SpeedSignal,
        /// What has a drive turn backward.
        Direction,
        /// What a drive has to have to give anything: a pair of points for each channel.
        SafeStop,
    }
}

crate::word_enum! {
    /// How a safety relay is reset.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Resets {
        ByItself,
        ByHand,
        /// When the button was pressed and is let go.
        ByHandLetGo,
    }
}

crate::word_enum! {
    /// When a contact or a pole moves.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum WayMoves {
        #[default]
        WithDevice,
        /// Only when its device trips.
        OnTrip,
        /// The main poles of an overload relay.
        Never,
        /// The delayed contacts of a timer or a safety relay.
        AfterItsTime,
    }
}

crate::word_enum! {
    /// When the delayed ways of a timer are moved.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum TimerFunction {
        /// From its time after the coil comes on, until the coil goes off.
        OnDelay,
        /// From the coil coming on until its time after the coil goes off.
        OffDelay,
        /// From the coil coming on, for its time. They go back early when the coil goes off.
        Pulse,
        /// While the coil is on: half the time moved, half not, beginning moved.
        Flashing,
    }
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// One contact or pole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionWay {
    pub pole: PoleKind,
    /// Its two points; of a change-over the common, the closed side and the open side.
    pub points: Vec<PointKey>,
    /// A main pole rather than an auxiliary contact.
    #[serde(default, skip_serializing_if = "is_default")]
    pub power: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub moves: WayMoves,
    /// Of a switch that turns: the positions it is closed in, counted from 0. A change-over is over in them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed_in: Vec<u32>,
}

/// A position that a switch goes back from by itself when it is let go, and the one it goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spring {
    pub from: u32,
    pub to: u32,
}

/// What a switch that turns does when it is let go. Where nobody says it, there is none of this: what is under that counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "WrittenSprings", into = "WrittenSprings")]
pub enum Springs {
    /// It stays in every position, also where what is under this says that it springs.
    AllStay,
    /// It goes back from these, and stays in the others.
    Back(Vec<Spring>),
}

/// [`Springs`] in the file: `"all_stay"`, or the list.
#[derive(Serialize, Deserialize)]
#[serde(untagged, expecting = "\"all_stay\", or a list as [{\"from\": 2, \"to\": 1}]")]
enum WrittenSprings {
    Word(AllStay),
    Back(Vec<Spring>),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AllStay {
    AllStay,
}

impl From<WrittenSprings> for Springs {
    fn from(written: WrittenSprings) -> Springs {
        match written {
            WrittenSprings::Word(AllStay::AllStay) => Springs::AllStay,
            WrittenSprings::Back(back) => Springs::Back(back),
        }
    }
}

impl From<Springs> for WrittenSprings {
    fn from(springs: Springs) -> WrittenSprings {
        match springs {
            Springs::AllStay => WrittenSprings::Word(AllStay::AllStay),
            Springs::Back(back) => WrittenSprings::Back(back),
        }
    }
}

impl Springs {
    /// The positions it goes back from.
    pub fn back(&self) -> &[Spring] {
        match self {
            Springs::AllStay => &[],
            Springs::Back(back) => back,
        }
    }

    /// Where it goes from `position` when it is let go. `None`: it stays there.
    pub fn back_from(&self, position: u32) -> Option<u32> {
        self.back().iter().find(|s| s.from == position).map(|s| s.to)
    }

    /// The lowest position it stays in: it stands there while no hand is on it.
    pub fn rests_in(&self) -> u32 {
        (0..).find(|p| self.back_from(*p).is_none()).unwrap_or_default()
    }

    /// Why they are not those of a switch with so many positions, if they are not.
    pub fn problem(&self, positions: u32) -> Option<String> {
        let Springs::Back(back) = self else { return None };
        if back.is_empty() {
            return Some("its springs name no position; one that stays in all of them says all_stay".into());
        }
        for (i, spring) in back.iter().enumerate() {
            let Spring { from, to } = *spring;
            if from.max(to) >= positions {
                return Some(format!("it goes back from {from} to {to}, and has no such position"));
            }
            if back.iter().take(i).any(|s| s.from == from) {
                return Some(format!("it goes back from position {from} twice"));
            }
            if self.back_from(to).is_some() {
                return Some(format!("it goes back from {from} to {to}, where it does not stay"));
            }
        }
        None
    }
}

/// The figures of a function.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Figures {
    /// What it is made for: its coil, its electronics, its input, the load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voltage: Option<RatedVoltage>,
    /// What a power supply or a drive gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gives: Option<RatedVoltage>,
    /// What it draws at its voltage: one of the two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amps: Option<Amps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watts: Option<Watts>,
    /// The current a breaker is made for, or the most a power supply gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_amps: Option<Amps>,
    /// What a motor breaker or an overload relay is set to on its dial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dial_amps: Option<Amps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<TripCurve>,
    /// How many positions a switch that turns has. Left out where they have names, which are as many.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positions: Option<u32>,
    /// The names of its positions, in the order they stand in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub position_names: Vec<PositionName>,
    /// The position it rests in, and is drawn in. Left out: the lowest it stays in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<u32>,
    /// From which of them it goes back by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub springs: Option<Springs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<TimerFunction>,
    /// The time of a timer, or of the delayed outputs of a safety relay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<u32>,
    /// Left out: by hand, when the button is let go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets: Option<Resets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<AnalogSignal>,
    /// What the ends of the signal stand for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<SignalRange>,
    /// The speed of a drive that has no signal for it, as a part of its full speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_percent: Option<Percent>,
    /// How long a drive takes to its full speed, and back to a stand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down_ms: Option<u32>,
}

impl Figures {
    /// How many positions it has: as many as have names, or the number that is said.
    pub fn count_positions(&self) -> Option<u32> {
        if self.position_names.is_empty() { self.positions } else { u32::try_from(self.position_names.len()).ok() }
    }

    /// The position it rests in: the one that is said, or the lowest it stays in.
    pub fn rests_in(&self) -> u32 {
        self.rest.unwrap_or_else(|| self.springs.as_ref().map(Springs::rests_in).unwrap_or_default())
    }

    /// These, and where one is left out that of `under`. Amps and watts say one thing: `under`'s count only where neither is said
    /// here.
    pub fn over(&self, under: &Figures) -> Figures {
        let draws = self.amps.is_some() || self.watts.is_some();
        Figures {
            voltage: self.voltage.or(under.voltage),
            gives: self.gives.or(under.gives),
            amps: if draws { self.amps } else { under.amps },
            watts: if draws { self.watts } else { under.watts },
            rated_amps: self.rated_amps.or(under.rated_amps),
            dial_amps: self.dial_amps.or(under.dial_amps),
            curve: self.curve.or(under.curve),
            // Names and a count say one thing: what is under counts only where neither is said here.
            positions: if self.position_names.is_empty() { self.positions.or(under.positions) } else { self.positions },
            position_names: if self.position_names.is_empty() && self.positions.is_none() {
                under.position_names.clone()
            } else {
                self.position_names.clone()
            },
            rest: self.rest.or(under.rest),
            springs: self.springs.clone().or_else(|| under.springs.clone()),
            timing: self.timing.or(under.timing),
            time_ms: self.time_ms.or(under.time_ms),
            resets: self.resets.or(under.resets),
            signal: self.signal.clone().or_else(|| under.signal.clone()),
            range: self.range.clone().or_else(|| under.range.clone()),
            speed_percent: self.speed_percent.or(under.speed_percent),
            up_ms: self.up_ms.or(under.up_ms),
            down_ms: self.down_ms.or(under.down_ms),
        }
    }

    /// Why they are not well formed, if they are not.
    pub fn problem(&self) -> Option<String> {
        let numbers = [
            ("voltage", self.voltage.map(|v| v.volts.0)),
            ("gives", self.gives.map(|v| v.volts.0)),
            ("amps", self.amps.map(|v| v.0)),
            ("watts", self.watts.map(|v| v.0)),
            ("rated_amps", self.rated_amps.map(|v| v.0)),
            ("dial_amps", self.dial_amps.map(|v| v.0)),
        ];
        if let Some((word, _)) = numbers.iter().find(|(_, v)| v.is_some_and(|v| !(v.is_finite() && v > 0.0))) {
            return Some(format!("its {word} is not a number above 0"));
        }
        if self.amps.is_some() && self.watts.is_some() {
            return Some("it has both amps and watts".into());
        }
        if self.positions.is_some_and(|n| !(FEWEST_POSITIONS..=MOST_POSITIONS).contains(&n)) {
            return Some(format!("its positions are not {FEWEST_POSITIONS} to {MOST_POSITIONS}"));
        }
        if self.positions.is_some() && !self.position_names.is_empty() {
            return Some("it has both names of its positions and how many there are".into());
        }
        if !self.position_names.is_empty() && !(FEWEST_POSITIONS..=MOST_POSITIONS).contains(&self.count_positions().unwrap_or_default()) {
            return Some(format!("the names of its positions are not {FEWEST_POSITIONS} to {MOST_POSITIONS}"));
        }
        let positions = self.count_positions().unwrap_or(MOST_POSITIONS);
        if let Some(why) = self.springs.as_ref().and_then(|s| s.problem(positions)) {
            return Some(why);
        }
        if let Some(rest) = self.rest {
            if rest >= positions {
                return Some(format!("it rests in position {rest}, which it does not have"));
            }
            if self.springs.as_ref().is_some_and(|s| s.back_from(rest).is_some()) {
                return Some(format!("it rests in position {rest}, where it does not stay"));
            }
        }
        if self.speed_percent.is_some_and(|p| !(p.0 > 0.0 && p.0 <= 100.0)) {
            return Some("its speed_percent is not above 0, to 100".into());
        }
        None
    }

    /// The word of the first of them that a device of type `t` has a field of its own for.
    pub fn typed_elsewhere(&self, t: &DeviceType) -> Option<&'static str> {
        let has = |is: bool, word: &'static str| is.then_some(word);
        let watts = || has(self.watts.is_some(), "watts");
        let voltage = || has(self.voltage.is_some(), "voltage");
        let amps = || has(self.amps.is_some(), "amps");
        let rated = || has(self.rated_amps.is_some(), "rated_amps");
        match t {
            DeviceType::Switching(s) => match s.operator {
                Operator::Coil(_) | Operator::SolidState(_) => voltage().or_else(watts),
                Operator::Manual => None,
            },
            DeviceType::Protection(p) => match p {
                Protection::Mcb(_) | Protection::Rcbo(_) => rated().or(has(self.curve.is_some(), "curve")),
                Protection::Fuse(_)
                | Protection::FuseTerminalBlock(_)
                | Protection::FuseBank(_)
                | Protection::ElectronicProtector(_)
                | Protection::Rcd(_)
                | Protection::MotorBreaker(_)
                | Protection::Overload(_) => rated(),
            },
            DeviceType::Sensor(_) => voltage().or_else(amps).or(has(self.signal.is_some(), "signal")).or(has(self.range.is_some(), "range")),
            DeviceType::PowerSupply(_) => voltage().or(has(self.gives.is_some(), "gives")).or_else(rated),
            DeviceType::Motor(_) | DeviceType::Load(_) | DeviceType::Indicator(_) => voltage().or_else(amps).or_else(watts),
            DeviceType::TerminalStrip(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => None,
        }
    }

    /// Those that a device of type `t` has in the fields of its own rating.
    pub fn typed_as(t: &DeviceType) -> Figures {
        let mut out = Figures::default();
        match t {
            DeviceType::Switching(s) => {
                if let Operator::Coil(c) | Operator::SolidState(c) = &s.operator {
                    (out.voltage, out.watts) = (c.voltage, c.power);
                }
            }
            DeviceType::Protection(p) => {
                out.rated_amps = p.rated_current(None);
                out.curve = match p {
                    Protection::Mcb(b) => b.curve,
                    Protection::Rcbo(r) => r.curve,
                    Protection::Fuse(_)
                    | Protection::FuseTerminalBlock(_)
                    | Protection::FuseBank(_)
                    | Protection::ElectronicProtector(_)
                    | Protection::Rcd(_)
                    | Protection::MotorBreaker(_)
                    | Protection::Overload(_) => None,
                };
            }
            DeviceType::Sensor(s) => {
                out.voltage = s.supply;
                out.amps = s.no_load_current.map(|ma| Amps(ma.0 / 1000.0));
                out.signal = if let Some(Signal::AnalogIn(signal)) = &s.signal { Some(signal.clone()) } else { None };
                out.range = s.range.clone();
            }
            DeviceType::PowerSupply(PowerSupply::Psu(p)) => (out.voltage, out.gives, out.rated_amps) = (p.input, p.output, p.output_current),
            DeviceType::PowerSupply(PowerSupply::Transformer(p)) => (out.voltage, out.gives, out.rated_amps) = (p.input, p.output, p.output_current),
            DeviceType::Load(l) => (out.voltage, out.amps, out.watts) = (l.rated_voltage, l.rated_current, l.rated_power),
            DeviceType::Indicator(i) => {
                (out.voltage, out.watts) = (i.rated_voltage, i.power);
                out.amps = i.rated_current.map(|ma| Amps(ma.0 / 1000.0));
            }
            DeviceType::Motor(m) => {
                let current = if m.kind == MotorKind::Dc { Current::Dc } else { Current::Ac };
                out.voltage = m.rated_voltage.map(|volts| RatedVoltage { volts, current });
                (out.amps, out.watts) = (m.rated_current, m.rated_power);
            }
            DeviceType::TerminalStrip(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => {}
        }
        // They say one thing: the current is the one that is measured.
        out.watts = out.watts.filter(|_| out.amps.is_none());
        out
    }

    /// Puts those that `t` has a field for into it, and leaves the others.
    pub fn type_into(self, t: &mut DeviceType) -> Figures {
        let own = self.clone();
        match t {
            DeviceType::Switching(s) => {
                if let Operator::Coil(c) | Operator::SolidState(c) = &mut s.operator {
                    (c.voltage, c.power) = (own.voltage.or(c.voltage), own.watts.or(c.power));
                }
            }
            DeviceType::Protection(p) => {
                let (rated, curve) = (own.rated_amps, own.curve);
                match p {
                    Protection::Mcb(b) => (b.rated_current, b.curve) = (rated.or(b.rated_current), curve.or(b.curve)),
                    Protection::Rcbo(b) => (b.rated_current, b.curve) = (rated.or(b.rated_current), curve.or(b.curve)),
                    Protection::Fuse(f) | Protection::FuseTerminalBlock(f) => f.rating.rated_current = rated.or(f.rating.rated_current),
                    Protection::Rcd(r) => r.rated_current = rated.or(r.rated_current),
                    Protection::MotorBreaker(m) => m.rated_current = rated.or(m.rated_current),
                    // Each output of these has its own, and an overload relay has a range.
                    Protection::FuseBank(_) | Protection::ElectronicProtector(_) | Protection::Overload(_) => return own,
                }
            }
            DeviceType::Sensor(s) => {
                s.supply = own.voltage.or(s.supply);
                s.no_load_current = own.amps.map(|a| MilliAmps(a.0 * 1000.0)).or(s.no_load_current);
                s.signal = own.signal.map(Signal::AnalogIn).or(s.signal.take());
                s.range = own.range.or(s.range.take());
            }
            DeviceType::PowerSupply(PowerSupply::Psu(p)) => {
                (p.input, p.output, p.output_current) = (own.voltage.or(p.input), own.gives.or(p.output), own.rated_amps.or(p.output_current));
            }
            DeviceType::PowerSupply(PowerSupply::Transformer(p)) => {
                (p.input, p.output, p.output_current) = (own.voltage.or(p.input), own.gives.or(p.output), own.rated_amps.or(p.output_current));
            }
            DeviceType::Load(l) => {
                (l.rated_voltage, l.rated_current, l.rated_power) =
                    (own.voltage.or(l.rated_voltage), own.amps.or(l.rated_current), own.watts.or(l.rated_power));
            }
            DeviceType::Indicator(i) => {
                (i.rated_voltage, i.power) = (own.voltage.or(i.rated_voltage), own.watts.or(i.power));
                i.rated_current = own.amps.map(|a| MilliAmps(a.0 * 1000.0)).or(i.rated_current);
            }
            DeviceType::Motor(m) => {
                m.rated_voltage = own.voltage.map(|v| v.volts).or(m.rated_voltage);
                (m.rated_current, m.rated_power) = (own.amps.or(m.rated_current), own.watts.or(m.rated_power));
            }
            DeviceType::TerminalStrip(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => {}
        }
        self.without_typed(t)
    }

    /// They without those that a stored type `t` has a field for.
    pub fn without_typed(mut self, t: &DeviceType) -> Figures {
        while let Some(word) = self.typed_elsewhere(t) {
            match word {
                "voltage" => self.voltage = None,
                "gives" => self.gives = None,
                "amps" => self.amps = None,
                "watts" => self.watts = None,
                "rated_amps" => self.rated_amps = None,
                "curve" => self.curve = None,
                "signal" => self.signal = None,
                "range" => self.range = None,
                _ => return self,
            }
        }
        self
    }

    /// Why they cannot stand beside a stored type `t`, if they cannot.
    fn problem_beside(&self, t: &DeviceType) -> Option<String> {
        self.typed_elsewhere(t).map(|word| format!("its {word} is typed as its rating, and is not kept twice"))
    }
}

/// One function of a device, as a symbol says it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Function {
    /// Left out: nobody has said it, or the stored type of the device does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<FunctionKind>,
    /// Its points by what they are for; of a plus and a minus the plus first.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub points: BTreeMap<PointUse, Vec<PointKey>>,
    /// The channels of a safety relay, one or two, each of two points.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<Vec<PointKey>>,
    /// The points a passthrough joins, group by group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<Vec<PointKey>>,
    /// Its contacts and poles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ways: Vec<FunctionWay>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub figures: Figures,
}

impl Function {
    /// Every group of points it names.
    pub fn groups(&self) -> impl Iterator<Item = &Vec<PointKey>> {
        self.points.values().chain(&self.channels).chain(&self.joins).chain(self.ways.iter().map(|w| &w.points))
    }

    /// Why it is not well formed on a symbol with the points `keys`, if it is not.
    fn problem(&self, keys: &BTreeSet<&PointKey>) -> Option<String> {
        if let Some(k) = self.groups().flatten().find(|k| !keys.contains(k)) {
            return Some(format!("it names point {k}, which the symbol does not have"));
        }
        // The two channels of a safe stop can have one return.
        let is_twice = |g: &[PointKey]| g.is_empty() || g.iter().collect::<BTreeSet<_>>().len() != g.len();
        let stops = self.points.get(&PointUse::SafeStop);
        let others = self.groups().filter(|g| stops.is_none_or(|s| !std::ptr::eq(*g, s)));
        if others.map(Vec::as_slice).chain(stops.into_iter().flat_map(|s| s.chunks(2))).any(is_twice) {
            return Some("a group of its points is empty or has one point twice".into());
        }
        if self.channels.len() > 2 || self.channels.iter().any(|c| c.len() != 2) {
            return Some("its channels are not one or two pairs of points".into());
        }
        if self.ways.len() > MAX_WAYS {
            return Some(format!("it has more than {MAX_WAYS} contacts and poles"));
        }
        for way in &self.ways {
            let count = match way.pole {
                PoleKind::No | PoleKind::Nc => 2,
                PoleKind::Co => 3,
            };
            if way.points.len() != count {
                return Some(format!("a contact or pole of kind {} does not have {count} points", way.pole.word()));
            }
            let positions = self.figures.count_positions().unwrap_or(MOST_POSITIONS);
            if way.closed_in.iter().any(|p| *p >= positions) {
                return Some("a contact is closed in a position it does not have".into());
            }
        }
        self.figures.problem()
    }
}

/// One function of a device, as a part or a device says it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaidFunction {
    /// Over its symbol's; left out while it is as that says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<FunctionKind>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub figures: Figures,
    /// The ready contacts that are closed in other positions than the symbol says. Only a device says it, of what it is itself.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub closed_in: crate::objects::smart::ClosedIn,
}

/// The functions of a device: what it is itself, and what else is in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(serialize = "T: Serialize + Default + PartialEq", deserialize = "T: Deserialize<'de> + Default"))]
pub struct Functions<T> {
    #[serde(default, skip_serializing_if = "is_default")]
    pub main: T,
    /// The further functions, by their keys.
    #[serde(default = "BTreeMap::new", skip_serializing_if = "BTreeMap::is_empty")]
    pub further: BTreeMap<FunctionKey, T>,
}

impl<T: Default> Default for Functions<T> {
    fn default() -> Self {
        Functions { main: T::default(), further: BTreeMap::new() }
    }
}

impl<T: Default + PartialEq> Functions<T> {
    /// Whether it says nothing.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Each function, the main one first with no key.
    pub fn all(&self) -> impl Iterator<Item = (Option<&FunctionKey>, &T)> {
        std::iter::once((None, &self.main)).chain(self.further.iter().map(|(k, f)| (Some(k), f)))
    }

    /// The function `key` names; without one the main one.
    pub fn get(&self, key: Option<&FunctionKey>) -> Option<&T> {
        key.map_or(Some(&self.main), |k| self.further.get(k))
    }

    fn first_problem(&self, of: impl Fn(&T) -> Option<String>) -> Option<String> {
        if self.further.len() > MAX_FURTHER {
            return Some(format!("it has more than {MAX_FURTHER} further functions"));
        }
        self.all().find_map(|(key, f)| {
            let why = of(f)?;
            Some(key.map_or(why.clone(), |k| format!("{why} (its function {k})")))
        })
    }
}

/// What a symbol says of the device it draws.
///
/// # Example
/// ```
/// use ecad_model::objects::behaviour::{Behaviour, FunctionKind};
/// let stop: Behaviour = serde_json::from_str(r#"{"main":{"kind":"switch","ways":[{"pole":"nc","points":["11","12"]}]}}"#).unwrap();
/// assert_eq!(stop.main.kind, Some(FunctionKind::Switch));
/// assert!(stop.problem(&[], &ecad_model::DeviceType::General).is_some(), "a symbol with no such points");
/// ```
pub type Behaviour = Functions<Function>;

/// What a part or a device says over its symbol.
pub type Said = Functions<SaidFunction>;

impl Functions<Function> {
    /// Why it is not well formed on a symbol of type `t` with the points `keys`, if it is not.
    pub fn problem(&self, keys: &[PointKey], t: &DeviceType) -> Option<String> {
        let keys: BTreeSet<&PointKey> = keys.iter().collect();
        self.first_problem(|f| f.problem(&keys)).or_else(|| self.main.figures.problem_beside(t))
    }

    /// It with what `said` says over it: a kind and figures, function by function. One that only `said` has comes with no points.
    pub fn with(&self, said: &Said) -> Behaviour {
        let over = |under: &Function, said: &SaidFunction| {
            let mut f = Function { kind: said.kind.or(under.kind), figures: said.figures.over(&under.figures), ..under.clone() };
            for (number, positions) in &said.closed_in {
                if let Some(way) = number.checked_sub(1).and_then(|n| crate::objects::smart::contact_way_mut(&mut f, n)) {
                    way.closed_in.clone_from(positions);
                }
            }
            f
        };
        let mut out = Behaviour { main: over(&self.main, &said.main), further: self.further.clone() };
        for (key, said) in &said.further {
            let under = self.further.get(key).cloned().unwrap_or_default();
            out.further.insert(key.clone(), over(&under, said));
        }
        out
    }

    /// It on a symbol that has only the points `keys` left: what names one that is gone goes with it.
    pub fn kept_on(&self, keys: &[PointKey]) -> Behaviour {
        let has = |group: &Vec<PointKey>| group.iter().all(|k| keys.contains(k));
        let kept = |f: &Function| Function {
            points: f.points.iter().filter(|(_, g)| has(g)).map(|(u, g)| (*u, g.clone())).collect(),
            channels: f.channels.iter().filter(|g| has(g)).cloned().collect(),
            joins: f.joins.iter().filter(|g| has(g)).cloned().collect(),
            ways: f.ways.iter().filter(|w| has(&w.points)).cloned().collect(),
            ..f.clone()
        };
        Behaviour { main: kept(&self.main), further: self.further.iter().map(|(k, f)| (k.clone(), kept(f))).collect() }
    }
}

impl Functions<SaidFunction> {
    /// Why it is not well formed, if it is not.
    pub fn problem(&self) -> Option<String> {
        let closed = |f: &SaidFunction| {
            let most = f.figures.count_positions().unwrap_or(MOST_POSITIONS);
            let is_contact = |n: &usize| (1..=crate::objects::smart::MOST).contains(n);
            if !f.closed_in.keys().all(is_contact) {
                return Some("it says where a contact is closed that no symbol has".to_string());
            }
            let wrong = f.closed_in.values().flatten().any(|p| *p >= most);
            wrong.then(|| "a contact is closed in a position it does not have".to_string())
        };
        self.first_problem(|f| f.figures.problem().or_else(|| closed(f)))
    }

    /// Why it is not well formed on a device of type `t`: also a dial that is set outside the range `t` stores.
    pub fn problem_on(&self, t: &DeviceType) -> Option<String> {
        if let Some(why) = self.problem().or_else(|| self.main.figures.problem_beside(t)) {
            return Some(why);
        }
        let dial = self.main.figures.dial_amps?;
        let range = if let DeviceType::Protection(p) = t { p.dial_range() } else { None }?;
        let outside = dial.0 < range.low.0 || dial.0 > range.high.0;
        outside.then(|| format!("its dial at {} A is outside its range, {} to {} A", dial.0, range.low.0, range.high.0))
    }

    /// It over what `under` says.
    pub fn over(&self, under: &Said) -> Said {
        let over = |own: &SaidFunction, under: &SaidFunction| SaidFunction {
            kind: own.kind.or(under.kind),
            figures: own.figures.over(&under.figures),
            closed_in: under.closed_in.iter().chain(&own.closed_in).map(|(n, p)| (*n, p.clone())).collect(),
        };
        let mut out = Said { main: over(&self.main, &under.main), further: under.further.clone() };
        for (key, own) in &self.further {
            let below = under.further.get(key).cloned().unwrap_or_default();
            out.further.insert(key.clone(), over(own, &below));
        }
        out
    }
}

impl std::fmt::Display for Said {
    /// The kind of each function said, and whether it has figures.
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let said = self.all().map(|(key, f)| {
            let kind = f.kind.map_or("as its symbol", FunctionKind::name);
            let of = key.map(|k| format!("{k}: ")).unwrap_or_default();
            let figures = if f.figures == Figures::default() { "" } else { ", with figures of its own" };
            format!("{of}{kind}{figures}")
        });
        to.write_str(&said.collect::<Vec<_>>().join("; "))
    }
}

/// When a state of a symbol holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateWhen {
    /// The function is on, or worked: a coil that is pulled in, a button that is pressed, a lamp that is lit.
    Worked,
    /// A breaker, a fuse or an overload relay that has tripped.
    Tripped,
    /// A switch that turns stands in this position, counted from 0.
    Position(u32),
}

/// One state a symbol can be drawn in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolState {
    pub key: StateKey,
    pub name: StateName,
    pub when: StateWhen,
    /// The further function it is of; left out for the main one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<FunctionKey>,
}

/// A graphic of a symbol. It reads as the shape it is, and is stored as that alone while no state hides it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "Written")]
pub struct Graphic {
    pub shape: Primitive,
    /// The states it is not drawn in. It says so itself, so that it holds wherever the graphic stands among the others.
    pub hidden_in: Vec<StateKey>,
}

impl From<Primitive> for Graphic {
    fn from(shape: Primitive) -> Graphic {
        Graphic { shape, hidden_in: Vec::new() }
    }
}

impl Serialize for Graphic {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        if self.hidden_in.is_empty() {
            return self.shape.serialize(to);
        }
        let mut out = to.serialize_struct("Graphic", 2)?;
        out.serialize_field("graphic", &self.shape)?;
        out.serialize_field("hidden_in", &self.hidden_in)?;
        out.end()
    }
}

/// A graphic as it is read.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Hidden { graphic: Primitive, hidden_in: Vec<StateKey> },
    Shape(Primitive),
}

impl From<Written> for Graphic {
    fn from(w: Written) -> Graphic {
        match w {
            Written::Hidden { graphic, hidden_in } => Graphic { shape: graphic, hidden_in },
            Written::Shape(shape) => shape.into(),
        }
    }
}

impl std::ops::Deref for Graphic {
    type Target = Primitive;

    fn deref(&self) -> &Primitive {
        &self.shape
    }
}

/// Something that is drawn in some states alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnlyIn {
    pub states: Vec<StateKey>,
    #[serde(rename = "graphic")]
    pub shape: Primitive,
}

/// The states of a symbol, and what is drawn in them alone.
///
/// # Semantics
/// - At rest none of them holds, and the symbol is drawn as [`Definition::graphics`](crate::Definition) has it. That is how every page,
///   print and export draws it.
/// - What is drawn in a state alone stands apart from those graphics ([`SymbolStates::only_in`]), so nothing at rest can show it.
/// - No two states of one function hold for the same thing, so at most one of each function holds at a time.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolStates {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list: Vec<SymbolState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only_in: Vec<OnlyIn>,
}

impl SymbolStates {
    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty() && self.only_in.is_empty()
    }

    /// Why they are not well formed on a symbol with these `graphics` that says `behaviour`, if they are not.
    pub fn problem(&self, graphics: &[Graphic], behaviour: &Behaviour) -> Option<String> {
        if self.list.len() > MAX_STATES {
            return Some(format!("it has more than {MAX_STATES} states"));
        }
        let mut keys: BTreeSet<&StateKey> = BTreeSet::new();
        for (i, state) in self.list.iter().enumerate() {
            if !keys.insert(&state.key) {
                return Some(format!("two of its states have the key {}", state.key));
            }
            let Some(function) = behaviour.get(state.function.as_ref()) else {
                return Some(format!("its state {} is of a function it does not have", state.name));
            };
            if let StateWhen::Position(p) = state.when
                && p >= function.figures.count_positions().unwrap_or(MOST_POSITIONS)
            {
                return Some(format!("its state {} is of a position it does not have", state.name));
            }
            let is_turned = |when: StateWhen| matches!(when, StateWhen::Position(_));
            // One that turns is always in a position, so nothing else says how it stands.
            let both = |x: &&SymbolState| x.function == state.function && (x.when == state.when || is_turned(x.when) != is_turned(state.when));
            if let Some(other) = self.list.iter().take(i).find(both) {
                return Some(format!("its states {} and {} can hold at the same time", other.name, state.name));
            }
        }
        if self.only_in.iter().any(|o| o.states.is_empty()) {
            return Some("something is drawn in a state alone and names none".into());
        }
        for named in graphics.iter().map(|g| &g.hidden_in).chain(self.only_in.iter().map(|o| &o.states)) {
            if named.iter().collect::<BTreeSet<_>>().len() != named.len() {
                return Some("one of its graphics names a state twice".into());
            }
            if let Some(key) = named.iter().find(|k| !keys.contains(k)) {
                return Some(format!("one of its graphics names the state {key}, which it does not have"));
            }
        }
        (!self.only_in.iter().all(|o| o.shape.is_finite())).then(|| "a graphic of one of its states is not finite".into())
    }
}
