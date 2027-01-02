//! Analogue values while a circuit is tried: what is set, what is read, and what is wrong with a signal.
//!
//! # Semantics
//! - A person sets the value of a sensor and of an analogue output ([`Act::Set`](super::Act::Set)). Without its supply it gives nothing, and
//!   the value stays set.
//! - An input of a current or a voltage reads what is really between its points. An input of a thermometer reads the value of the one
//!   whose points its own reach by wires, joins and closed ways alone.
//! - A sensor or an output can fail beyond a side of its range ([`Fault::Under`](super::Fault::Under)). What it was set to stays beneath that, and setting it by hand
//!   ends the fault. A thermometer is shorted then, or broken.
//! - An input that is forced reads what it is forced to, whatever its card has. Without its supply a card reads nothing at the others.
//! - **What is wrong** is told at the input, where a person looks first; what only the source of a signal shows is told there. Nothing is
//!   told of a channel with no wire, nor of a signal that comes to something nothing is known of ([`Circuit::not_known`]).
//!
//! [`Circuit::not_known`]: super::super::model::Circuit::not_known

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::model::{
    Card, Circuit, Kind, Part, Point, Probe, Rated, ReadsAt, Thing, Transmitter, ValueInput, ValueOutput, Wired, signal_points,
};
use super::super::signals::{Beyond, Carries, Side, Span, Value, beyond, carries, celsius, electrical, name, tidy};
use super::super::solve::signals::{Gives, Source};
use super::super::solve::{CLEAR_VOLTS, CURRENT_INPUT, drawing};
use super::fed::FeedPart;
use super::felt::{Taker, across};
use super::notices::What;
use super::parts::Standing;
use super::{About, Refused, Run};

/// Under so many mA an input for 4 to 20 mA is under its range, and under so many its loop is broken: a source that failed low still drives more.
const UNDER: f64 = 3.6;
const BROKEN_UNDER: f64 = 1.2;
/// An input says that it is over its end from this part of it.
const OVER: f64 = 1.05;
/// From this part of its end the wrong way round it says that.
const REVERSED: f64 = 0.02;
/// A source says that it cannot give its current when less than this part of it flows.
const ENOUGH: f64 = 0.98;

/// A sensor that gives a value.
#[derive(Debug, Clone)]
pub(super) struct TransmitterPart {
    made: Transmitter,
    pub(super) feed: FeedPart,
    value: f64,
    /// It failed, and gives what is beyond its range there.
    pub(super) beyond: Option<Side>,
}

impl TransmitterPart {
    pub(super) fn new(made: &Transmitter, marked: &BTreeSet<[Point; 2]>) -> TransmitterPart {
        let feed = match &made.wired {
            Wired::Fed { feed, .. } => FeedPart::new(Some(*feed), marked),
            // What is left for it in its loop is less than the voltage it is made for.
            Wired::Loop(feed) => {
                let rated = Rated { dc: Some(true), ..feed.rated };
                FeedPart::by(Taker::new(feed.ends, rated, marked).in_a_loop())
            }
            Wired::Thermometer(_) => FeedPart::new(None, marked),
        };
        TransmitterPart { made: made.clone(), feed, value: made.takes.low, beyond: None }
    }

    /// The amperes or volts it gives; none for a thermometer.
    pub(super) fn gives(&self) -> Option<f64> {
        let given = match self.beyond {
            Some(side) => beyond(&self.made.signal, side).and_then(|is| electrical(&self.made.signal, is)),
            None => self.made.gives(self.value),
        };
        given.filter(|_| self.feed.is_fed())
    }

    /// What it senses, or would for what it gives when it failed; none for a thermometer then.
    fn is(&self) -> Option<f64> {
        let Some(side) = self.beyond else { return Some(self.value) };
        Some(Span::of_signal(&self.made.signal)?.across(beyond(&self.made.signal, side)?, &self.made.takes))
    }
}

/// An analogue output.
#[derive(Debug, Clone)]
pub(super) struct OutputPart {
    made: ValueOutput,
    value: f64,
    pub(super) beyond: Option<Side>,
}

impl OutputPart {
    /// What it gives, in the unit of its signal.
    fn is(&self) -> f64 {
        self.beyond.and_then(|side| beyond(&self.made.signal, side)).unwrap_or(self.value)
    }
}

/// The analogue channels of a PLC card.
#[derive(Debug, Clone, Default)]
pub(super) struct ValueChannels {
    outputs: Vec<OutputPart>,
    /// The inputs that are forced, and to what.
    forced: BTreeMap<u32, f64>,
    inputs: BTreeSet<u32>,
}

impl ValueChannels {
    pub(super) fn new(made: &Card) -> ValueChannels {
        let low = |x: &ValueOutput| Span::of_signal(&x.signal).map_or(0.0, |s| s.low);
        ValueChannels {
            outputs: made.value_outputs.iter().map(|x| OutputPart { made: x.clone(), value: low(x), beyond: None }).collect(),
            forced: BTreeMap::new(),
            inputs: made.value_inputs.iter().map(|x| x.channel).collect(),
        }
    }

    /// The amperes or volts of each output.
    pub(super) fn gives(&self) -> Vec<Option<f64>> {
        self.outputs.iter().map(|x| electrical(&x.made.signal, x.is())).collect()
    }

    /// Has input `channel` read its signal again. Whether there is one.
    pub(super) fn let_go(&mut self, channel: u32) -> bool {
        self.forced.remove(&channel);
        self.inputs.contains(&channel)
    }

    pub(super) fn output(&mut self, channel: u32) -> Option<&mut OutputPart> {
        self.outputs.iter_mut().find(|x| x.made.channel == channel)
    }

    pub(super) fn has(&self, channel: u32) -> bool {
        self.inputs.contains(&channel)
    }
}

/// `value`, when it is one of those `thing` takes.
fn taken(takes: Option<Span>, value: f64) -> Result<f64, Refused> {
    let takes = takes.ok_or(Refused::NotThisKind)?;
    if takes.holds(value) { Ok(value) } else { Err(Refused::Outside { value, takes }) }
}

impl Run {
    /// Sets a sensor or an analogue output.
    pub(super) fn set(&mut self, thing: Thing, to: f64) -> Result<(), Refused> {
        let takes = self.circuit.takes(thing);
        match thing {
            Thing::Part(device) => {
                let Standing::Transmitter(sensor) = self.part(device)?.1 else { return Err(Refused::NotThisKind) };
                sensor.value = taken(takes, to)?;
            }
            Thing::Output(device, channel) => {
                let card = self.card_of(device)?;
                let is_other = card.output(channel).is_some();
                let Some(output) = card.values.output(channel) else {
                    return Err(if is_other { Refused::NotThisKind } else { Refused::NoSuchChannel });
                };
                output.value = taken(takes, to)?;
            }
            Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => return Err(Refused::NotThisKind),
        }
        Ok(())
    }

    /// Has an analogue input read `to`.
    pub(super) fn force_value(&mut self, device: Part, channel: u32, to: f64) -> Result<(), Refused> {
        let takes = self.circuit.takes(Thing::Input(device, channel));
        let card = self.card_of(device)?;
        if !card.values.has(channel) {
            return Err(if card.input(channel).is_some() { Refused::NotThisKind } else { Refused::NoSuchChannel });
        }
        card.values.forced.insert(channel, taken(takes, to)?);
        Ok(())
    }

    /// The value a person set a sensor or an analogue output to, whether or not it has its supply. `None`: it takes none.
    pub fn set_to(&self, thing: Thing) -> Option<f64> {
        match thing {
            Thing::Part(device) => {
                if let Standing::Transmitter(sensor) = self.parts.get(device.0)? {
                    Some(sensor.value)
                } else {
                    None
                }
            }
            Thing::Output(device, channel) => self.output_part(device, channel).map(|x| x.value),
            Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => None,
        }
    }

    fn output_part(&self, device: Part, channel: u32) -> Option<&OutputPart> {
        self.card(device)?.values.outputs.iter().find(|x| x.made.channel == channel)
    }

    /// Has a sensor or an analogue output fail beyond a side of its range, or be whole again.
    pub(super) fn set_beyond(&mut self, thing: Thing, side: Option<Side>) -> Result<(), Refused> {
        if self.circuit.signal(thing).is_none() || matches!(thing, Thing::Input(..)) {
            return Err(Refused::NotThisKind);
        }
        if side.is_some_and(|side| !self.circuit.has_side(thing, side)) {
            return Err(Refused::NothingUnder);
        }
        match thing {
            Thing::Part(device) => {
                let Standing::Transmitter(sensor) = self.part(device)?.1 else { return Err(Refused::NotThisKind) };
                sensor.beyond = side;
            }
            Thing::Output(device, channel) => self.card_of(device)?.values.output(channel).ok_or(Refused::NoSuchChannel)?.beyond = side,
            Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => return Err(Refused::NotThisKind),
        }
        Ok(())
    }

    /// The side of its range that a sensor or an analogue output failed beyond, whether or not it has its supply.
    pub fn failed_beyond(&self, thing: Thing) -> Option<Side> {
        match thing {
            Thing::Part(device) => {
                if let Standing::Transmitter(sensor) = self.parts.get(device.0)? {
                    sensor.beyond
                } else {
                    None
                }
            }
            Thing::Output(device, channel) => self.output_part(device, channel)?.beyond,
            Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => None,
        }
    }

    /// What a sensor or an analogue output gives, or an analogue input reads, beyond the range of its signal. `None`: it is within it, has no
    /// supply, or is forced.
    pub fn beyond(&self, thing: Thing) -> Option<Beyond> {
        let signal = self.circuit.signal(thing)?;
        let unit = Span::of_signal(signal)?.unit;
        let said = |side: Side, is: Option<f64>| Some(Beyond { side, is: Value { is: is.map(tidy), unit: unit.clone() } });
        match thing {
            Thing::Part(device) => {
                let Standing::Transmitter(sensor) = self.parts.get(device.0)? else { return None };
                let side = sensor.beyond.filter(|_| sensor.feed.is_fed())?;
                said(side, beyond(signal, side))
            }
            Thing::Output(device, channel) => {
                let side = self.output_part(device, channel)?.beyond.filter(|_| self.card(device).is_some_and(|c| c.feed.is_fed()))?;
                said(side, beyond(signal, side))
            }
            Thing::Input(device, channel) => {
                if self.forced_to(device, channel).is_some() || !self.card(device).is_some_and(|c| c.feed.is_fed()) {
                    return None;
                }
                let input = self.value_inputs(device).iter().find(|x| x.channel == channel)?;
                if let ReadsAt::Thermometer(probe) = &input.at {
                    return match self.temperature(input, probe) {
                        Err(What::SignalShorted { .. }) => said(Side::Under, None),
                        Err(What::LoopBroken { .. }) => said(Side::Over, None),
                        Err(_) | Ok(_) => None,
                    };
                }
                let value = self.measured(input)?;
                said(side_of(&Span::of_signal(signal)?, value)?, Some(value))
            }
            Thing::Wire(_) | Thing::Mains(_) => None,
        }
    }

    /// The value an analogue input is forced to. `None`: it is not forced, or there is no such input.
    pub fn forced_to(&self, device: Part, channel: u32) -> Option<f64> {
        self.card(device)?.values.forced.get(&channel).copied()
    }

    /// What a sensor or an analogue output gives, or an analogue input reads, at this moment. `None`: it has no value.
    pub fn value(&self, thing: Thing) -> Option<Value> {
        let unit = self.circuit.takes(thing)?.unit;
        let is = match thing {
            Thing::Part(device) => {
                let Standing::Transmitter(sensor) = self.parts.get(device.0)? else { return None };
                sensor.is().filter(|_| sensor.feed.is_fed())
            }
            Thing::Output(device, channel) => {
                self.output_part(device, channel).map(OutputPart::is).filter(|_| self.card(device).is_some_and(|c| c.feed.is_fed()))
            }
            Thing::Input(device, channel) => {
                let input = self.value_inputs(device).iter().find(|x| x.channel == channel)?;
                let read = || self.reads(input).filter(|_| self.card(device).is_some_and(|c| c.feed.is_fed()));
                self.forced_to(device, channel).or_else(read)
            }
            Thing::Wire(_) | Thing::Mains(_) => return None,
        };
        Some(Value { is: is.map(tidy), unit })
    }

    fn value_inputs(&self, device: Part) -> &[ValueInput] {
        let Some(Kind::Card(card)) = self.circuit.devices.get(device.0).and_then(|d| d.kind.as_ref()) else { return &[] };
        &card.value_inputs
    }

    /// What is between the points of an input for a current or a voltage, in mA or V. `None`: it is AC, or the input is for a thermometer.
    fn measured(&self, input: &ValueInput) -> Option<f64> {
        let ReadsAt::Ends(ends) = input.at else { return None };
        let volts = across(&self.solution, ends);
        if volts.ac_size() >= CLEAR_VOLTS {
            return None;
        }
        Some(if carries(&input.signal)? == Carries::Current { volts.dc / CURRENT_INPUT * 1000.0 } else { volts.dc })
    }

    fn reads(&self, input: &ValueInput) -> Option<f64> {
        match &input.at {
            ReadsAt::Ends(_) => self.measured(input).filter(|v| !is_reversed(input, *v)),
            ReadsAt::Thermometer(probe) => self.temperature(input, probe).ok(),
        }
    }

    /// The node of each of these points.
    fn nodes(&self, points: &[Point]) -> BTreeSet<usize> {
        points.iter().filter_map(|p| self.solution.node(*p)).collect()
    }

    /// Those of `points` with a wire, cut or not.
    fn wired(&self, points: &[Point]) -> Vec<Point> {
        points.iter().copied().filter(|p| self.wired.contains(p)).collect()
    }

    /// The value of the thermometer an input is wired to, in °C.
    fn temperature(&self, input: &ValueInput, probe: &Probe) -> Result<f64, What> {
        let channel = input.channel;
        let wired = self.wired(&probe.points);
        let own = self.nodes(&wired);
        let sensors = self.circuit.devices.iter().zip(&self.parts).filter_map(|(d, part)| {
            let (Some(Kind::Transmitter(made)), Standing::Transmitter(sensor)) = (&d.kind, part) else { return None };
            (!self.nodes(signal_points(made)).is_disjoint(&own)).then_some((made, sensor))
        });
        let mut sensors = sensors.collect::<Vec<_>>().into_iter();
        let broken = What::LoopBroken { channel, milliamps: None };
        let (Some((made, sensor)), None) = (sensors.next(), sensors.next()) else {
            return Err(if own.is_empty() || self.nodes(&probe.points).is_empty() { broken } else { self.none_or_many(channel, &own) });
        };
        if made.signal != input.signal {
            return Err(What::OtherSignal { channel, gives: name(&made.signal), reads: name(&input.signal) });
        }
        let Wired::Thermometer(at) = &made.wired else { return Err(broken) };
        let ends = self.wired(&at.points);
        let theirs = self.nodes(&ends);
        if ends.len() < 2 || wired.len() < 2 || !theirs.is_subset(&own) || !own.is_subset(&theirs) {
            return Err(broken);
        }
        if sensor.beyond == Some(Side::Over) {
            return Err(broken);
        }
        if theirs.len() < 2 || sensor.beyond == Some(Side::Under) {
            return Err(What::SignalShorted { channel: Some(channel) });
        }
        if let ([a, _], [b, _], true) = (&at.points[..], &probe.points[..], at.marked && probe.marked)
            && self.solution.node(*a) != self.solution.node(*b)
        {
            return Err(What::InputReversed { channel });
        }
        celsius(sensor.value, made.takes.unit.as_ref()).ok_or(broken)
    }

    /// Why an input finds not one thermometer: none, or several.
    fn none_or_many(&self, channel: u32, own: &BTreeSet<usize>) -> What {
        let of = |kind: &Option<Kind>| if let Some(Kind::Transmitter(made)) = kind { Some(self.nodes(signal_points(made))) } else { None };
        let any = self.circuit.devices.iter().filter_map(|d| of(&d.kind)).any(|theirs| !theirs.is_disjoint(own));
        if any { What::TwoSensors { channel } } else { What::LoopBroken { channel, milliamps: None } }
    }

    /// What is wrong with the analogue signals.
    pub(super) fn value_wrongs(&self) -> Vec<(About, What)> {
        let sources = self.shape.sources();
        let has_inputs = (0..self.circuit.devices.len()).any(|d| !self.value_inputs(Part(d)).is_empty());
        // At the first moment nothing has felt its supply yet.
        if self.now_ms == 0 || (sources.is_empty() && !has_inputs) {
            return Vec::new();
        }
        let web = Web::of(self);
        let mut out = Vec::new();
        for (i, source) in sources.iter().enumerate() {
            out.extend(self.source_wrong(&web, i, source).map(|what| (About::Device(Part(source.device)), what)));
        }
        for device in (0..self.circuit.devices.len()).map(Part) {
            if self.is_fed(device.0) {
                let wrongs = self.value_inputs(device).iter().flat_map(|input| self.input_wrongs(&web, sources, input));
                out.extend(wrongs.map(|what| (About::Device(device), what)));
            }
        }
        out
    }

    /// Whether a device feels its supply and still has it: what is told of one that just lost it would be gone at the next step.
    fn is_fed(&self, device: usize) -> bool {
        let feed = self.parts.get(device).and_then(Standing::feed);
        feed.is_some_and(|feed| feed.is_fed() && feed.has_supply(&self.solution, &self.figures))
    }

    /// Whether something is wired to a signal. Its second point can be the common of many, which says nothing of this one.
    fn is_used(&self, web: &Web, [out, back]: [Point; 2]) -> bool {
        let is_own = || self.solution.node(back).is_some_and(|n| !web.poles.contains(&n));
        self.wired.contains(&out) || (self.wired.contains(&back) && is_own())
    }

    /// The channel of a source, when it is an output of a PLC.
    fn channel_of(&self, source: &Source) -> Option<u32> {
        let Some(Kind::Card(card)) = &self.circuit.devices.get(source.device)?.kind else { return None };
        card.value_outputs.get(source.nth).map(|x| x.channel)
    }

    /// The signal of a source.
    fn signal_of(&self, source: &Source) -> Option<&'static str> {
        match self.circuit.devices.get(source.device)?.kind.as_ref()? {
            Kind::Transmitter(made) => Some(name(&made.signal)),
            Kind::Card(card) => card.value_outputs.get(source.nth).map(|x| name(&x.signal)),
            Kind::Passthrough
            | Kind::Disconnect
            | Kind::Breaker(_)
            | Kind::Hand(_)
            | Kind::Sensor
            | Kind::FedSensor(_)
            | Kind::Coil(_)
            | Kind::Impulse(_)
            | Kind::Latching(_)
            | Kind::Timer(_)
            | Kind::SafetyRelay(_)
            | Kind::Supply(_)
            | Kind::Load(_)
            | Kind::Release(_)
            | Kind::Drive(_) => None,
        }
    }

    /// The amperes or volts a source gives; none without its supply.
    fn given(&self, source: &Source) -> Option<f64> {
        self.parts.get(source.device)?.gives().get(source.nth).copied().flatten().filter(|_| self.is_fed(source.device))
    }

    fn source_wrong(&self, web: &Web, place: usize, source: &Source) -> Option<What> {
        let channel = self.channel_of(source);
        let [out, back] = source.ends;
        let is_alone = matches!(source.gives, Gives::Lets { alone: true, .. });
        let reached = web.reach(self.solution.node(out)?, Some(place));
        if !is_alone {
            if !self.is_used(web, source.ends) {
                return None;
            }
            if self.solution.is_made(source.ends) {
                return Some(What::SignalShorted { channel });
            }
            if !reached.contains(&self.solution.node(back)?) {
                return (!web.is_unknown(&reached)).then_some(What::GoesNowhere { channel });
            }
        }
        let (wanted, amps) = (self.given(source).filter(|_| source.is_current())?, self.solution.signal(place));
        let unknown = web.is_unknown(&reached) || (is_alone && web.is_unknown(&web.reach(self.solution.node(back)?, Some(place))));
        (amps < ENOUGH * wanted && !unknown).then_some(What::NotDriven { channel, milliamps: amps * 1000.0, wanted: wanted * 1000.0 })
    }

    fn input_wrongs(&self, web: &Web, sources: &[Source], input: &ValueInput) -> Vec<What> {
        let channel = input.channel;
        if input.at_other_point {
            return vec![What::OtherPoint { channel, reads: name(&input.signal) }];
        }
        let ends = match &input.at {
            ReadsAt::Ends(ends) => *ends,
            ReadsAt::Thermometer(probe) => {
                let own = self.nodes(&probe.points);
                let what = self.temperature(input, probe).err().filter(|_| !self.wired(&probe.points).is_empty());
                // Another sensor than one that is tried may be there.
                let is_told = |what: &What| !matches!(what, What::LoopBroken { .. }) || own.is_disjoint(&web.not_known);
                return what.filter(is_told).into_iter().collect();
            }
        };
        if !self.is_used(web, ends) {
            return Vec::new();
        }
        // What is at one of its points, and not only on the same supply.
        let own: BTreeSet<usize> = self.nodes(&ends).into_iter().filter(|n| !web.poles.contains(n)).collect();
        let electric: Vec<&Source> = sources.iter().filter(|s| !self.nodes(&s.ends).is_disjoint(&own)).collect();
        let thermometers = self.circuit.devices.iter().filter_map(|d| {
            let Some(Kind::Transmitter(Transmitter { wired: Wired::Thermometer(probe), signal, .. })) = &d.kind else { return None };
            (!self.nodes(&probe.points).is_disjoint(&own)).then(|| name(signal))
        });
        let reads = name(&input.signal);
        let other = electric.iter().filter_map(|s| self.signal_of(s)).chain(thermometers).find(|gives| *gives != reads);
        let mut out: Vec<What> = other.map(|gives| What::OtherSignal { channel, gives, reads }).into_iter().collect();
        let (Some(value), Some(span)) = (self.measured(input), Span::of_signal(&input.signal)) else {
            out.push(What::WrongSort { needs_dc: true });
            return out;
        };
        let unit = if carries(&input.signal) == Some(Carries::Current) { "mA" } else { "V" };
        if is_reversed(input, value) {
            out.push(What::InputReversed { channel });
        } else if let Some(side) = side_of(&span, value).filter(|side| *side == Side::Over || span.low < 0.0 || value >= BROKEN_UNDER) {
            let Span { low, high, .. } = span;
            out.push(What::Beyond { channel, side, reads: value, low, high, unit });
        } else if other.is_none() && (span.low <= 0.0 || value < BROKEN_UNDER) {
            if electric.iter().any(|s| self.given(s).is_none()) {
                out.push(What::NoSignal { channel });
            } else if span.low > 0.0 && !ends.iter().any(|p| self.solution.node(*p).is_some_and(|n| web.is_unknown(&web.reach(n, None)))) {
                out.push(What::LoopBroken { channel, milliamps: Some(value) });
            }
        }
        out
    }
}

/// The side of `span` that `value` is clearly beyond.
fn side_of(span: &Span, value: f64) -> Option<Side> {
    if value > OVER * span.high {
        return Some(Side::Over);
    }
    let is_under = if span.low < 0.0 { value < OVER * span.low } else { span.low > 0.0 && value < UNDER };
    is_under.then_some(Side::Under)
}

/// Whether what an input has is below nothing, for a signal that never is.
fn is_reversed(input: &ValueInput, value: f64) -> bool {
    Span::of_signal(&input.signal).is_some_and(|s| s.low >= 0.0 && value < -REVERSED * s.high)
}

/// What a current can go through beside wires and ways, from point to point. It does not change in a trial.
#[derive(Debug, Clone)]
pub(super) struct Paths {
    /// The points a supply comes out at.
    poles: Vec<Point>,
    /// The two points of each load and of each source of a signal, with the place of the source.
    pairs: Vec<([Point; 2], Option<usize>)>,
}

impl Paths {
    pub(super) fn of(circuit: &Circuit, sources: &[Source]) -> Paths {
        let mut poles: Vec<Point> = circuit.mains.iter().flat_map(|m| &m.lines).map(|l| l.point).collect();
        let mut pairs: Vec<([Point; 2], Option<usize>)> = Vec::new();
        for device in &circuit.devices {
            pairs.extend(drawing(device).into_iter().flat_map(|(_, ends)| ends).map(|ends| (ends, None)));
            if let Some(Kind::Supply(supply)) = &device.kind {
                poles.extend(supply.output);
                pairs.extend(supply.input.map(|ends| (ends, None)));
            }
            if let Some(Kind::Drive(drive)) = &device.kind {
                poles.extend(drive.output);
                pairs.extend(drive.fed_between().into_iter().map(|ends| (ends, None)));
            }
        }
        pairs.extend(sources.iter().enumerate().map(|(i, s)| (s.branch_ends(), Some(i))));
        Paths { poles, pairs }
    }
}

/// What a current can go through at this moment, from node to node.
struct Web {
    /// The nodes a supply comes out at. No search goes on past one.
    poles: BTreeSet<usize>,
    /// The nodes with something nothing is known of, but for the poles.
    not_known: BTreeSet<usize>,
    /// Of each node, those beyond a load or a source of a signal, with the place of the source.
    beside: BTreeMap<usize, Vec<(usize, Option<usize>)>>,
}

impl Web {
    fn of(run: &Run) -> Web {
        let poles: BTreeSet<usize> = run.nodes(&run.paths.poles);
        let mut beside: BTreeMap<usize, Vec<(usize, Option<usize>)>> = BTreeMap::new();
        for ([a, b], source) in &run.paths.pairs {
            if let (Some(a), Some(b)) = (run.solution.node(*a), run.solution.node(*b)) {
                beside.entry(a).or_default().push((b, *source));
                beside.entry(b).or_default().push((a, *source));
            }
        }
        let not_known = run.circuit.not_known.keys().filter_map(|p| run.solution.node(*p)).filter(|n| !poles.contains(n)).collect();
        Web { poles, not_known, beside }
    }

    /// Every node a current can come to from `from`, not through the source at `without`.
    fn reach(&self, from: usize, without: Option<usize>) -> BTreeSet<usize> {
        let mut seen = BTreeSet::from([from]);
        let mut next = VecDeque::from([from]);
        while let Some(node) = next.pop_front() {
            if node != from && self.poles.contains(&node) {
                continue;
            }
            for (to, source) in self.beside.get(&node).into_iter().flatten() {
                if (source.is_none() || *source != without) && seen.insert(*to) {
                    next.push_back(*to);
                }
            }
        }
        seen
    }

    fn is_unknown(&self, nodes: &BTreeSet<usize>) -> bool {
        !nodes.is_disjoint(&self.not_known)
    }
}
