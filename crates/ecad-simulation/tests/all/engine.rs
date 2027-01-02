//! The engine on circuits built by hand. The tests as scripts use the same circuits.

mod beyond;
mod coils;
pub(super) mod control;
mod electronics;
mod figures;
mod kept;
mod order;
mod parts;
mod power;
mod pulses;
pub(super) mod pump;
mod random;
mod safety;
pub(super) mod values;
pub(super) mod whole;
mod why;
mod windings;

use std::collections::BTreeMap;

use ecad_model::{DeviceId, PotentialId, WireId};
use ecad_simulation::model::{
    Breaker, Card, Circuit, Coil, Device, Feed, Figures, Hand, Input, Kind, Load, Mains, MainsLine, Moves, Part, Point, Rated, Shows, Supply, Thing,
    Volts, Way, Wire,
};
use ecad_simulation::run::{About, Act, Notice, Run, Source, State, What};

/// A circuit being drawn, its points by name.
#[derive(Default)]
pub(super) struct Drawing {
    pub(super) circuit: Circuit,
    names: BTreeMap<String, Point>,
}

/// A circuit being tried, its points still by name.
pub(super) struct Bench {
    pub(super) run: Run,
    names: BTreeMap<String, Point>,
}

fn ac(volts: f64, behind: f64) -> Volts {
    let (y, x) = behind.to_radians().sin_cos();
    Volts { ac: [volts * x, volts * y], dc: 0.0 }
}

fn rated(volts: f64, amps: Option<f64>) -> Rated {
    Rated { volts: Some(volts), dc: None, amps }
}

/// A main pole that closes when its device is switched on or pulled in.
const POLE: (bool, Moves, bool) = (false, Moves::WithDevice, true);
/// An auxiliary contact, open or closed at rest.
const NO: (bool, Moves, bool) = (false, Moves::WithDevice, false);
const NC: (bool, Moves, bool) = (true, Moves::WithDevice, false);

impl Drawing {
    fn point(&mut self, name: &str) -> Point {
        let next = self.names.len();
        let point = *self.names.entry(name.to_string()).or_insert(next);
        self.circuit.points = self.names.len();
        point
    }

    fn mains(&mut self, lines: &[(&str, Volts)]) -> Source {
        let lines =
            lines.iter().map(|(name, volts)| MainsLine { potential: PotentialId(self.point(name) as u128), point: self.point(name), volts: *volts });
        let lines = lines.collect();
        self.circuit.mains.push(Mains { lines });
        Source::Mains(self.circuit.mains.len() - 1)
    }

    /// 400/230 V: L1, L2, L3 and N.
    fn three_phases(&mut self) -> Source {
        self.mains(&[("L1", ac(230.0, 0.0)), ("L2", ac(230.0, 120.0)), ("L3", ac(230.0, 240.0)), ("N", Volts::default())])
    }

    /// 230 V: L and N.
    fn one_phase(&mut self) -> Source {
        self.mains(&[("L", ac(230.0, 0.0)), ("N", Volts::default())])
    }

    fn wire(&mut self, a: &str, b: &str) -> WireId {
        let id = WireId(self.circuit.wires.len() as u128 + 1);
        let ends = [self.point(a), self.point(b)];
        self.circuit.wires.push(Wire { id, ends });
        id
    }

    fn device(&mut self, kind: Option<Kind>, ways: &[(&str, &str, (bool, Moves, bool))]) -> Part {
        let part = Part(self.circuit.devices.len());
        let id = DeviceId(part.0 as u128 + 1);
        let ways = ways.iter().map(|(a, b, (closed_at_rest, moves, power))| Way {
            ends: [self.point(a), self.point(b)],
            closed_at_rest: *closed_at_rest,
            moves: *moves,
            power: *power,
        });
        let ways = ways.collect();
        self.circuit.devices.push(Device { id, kind, ways, unknown: Vec::new() });
        part
    }

    fn load(&mut self, shows: Shows, ends: &[&str], rated: Rated) -> Part {
        let ends = ends.iter().map(|e| self.point(e)).collect();
        self.device(Some(Kind::Load(Load { shows, ends, rated })), &[])
    }

    fn lamp(&mut self, a: &str, b: &str, volts: f64, amps: Option<f64>) -> Part {
        self.load(Shows::Lights, &[a, b], rated(volts, amps))
    }

    fn breaker(&mut self, amps: f64, at_once: Option<f64>, poles: &[(&str, &str)]) -> Part {
        let ways: Vec<_> = poles.iter().map(|(a, b)| (*a, *b, POLE)).collect();
        self.device(Some(Kind::Breaker(Breaker { rated: Some(amps), at_once, residual: false, by_hand: true })), &ways)
    }

    fn hand(&mut self, hand: Hand, a: &str, b: &str, way: (bool, Moves, bool)) -> Part {
        self.device(Some(Kind::Hand(hand)), &[(a, b, way)])
    }

    fn coil(&mut self, a: &str, b: &str, rated: Rated, ways: &[(&str, &str, (bool, Moves, bool))]) -> Part {
        let ends = [self.point(a), self.point(b)];
        self.device(Some(Kind::Coil(Coil { ends, rated })), ways)
    }

    fn feed(&mut self, plus: &str, minus: &str, amps: f64) -> Feed {
        Feed { ends: [self.point(plus), self.point(minus)], rated: Rated { volts: Some(24.0), dc: Some(true), amps: Some(amps) } }
    }

    /// 24 V DC on "+" and "-".
    fn dc_24v(&mut self) -> Source {
        self.mains(&[("+", Volts { ac: [0.0; 2], dc: 24.0 }), ("-", Volts::default())])
    }

    /// An input of 24 V DC, by the names of its two points.
    fn input(&mut self, channel: u32, plus: &str, minus: &str) -> Input {
        Input { channel, ends: [self.point(plus), self.point(minus)], rated: Rated { volts: Some(24.0), dc: Some(true), amps: None } }
    }

    fn card(&mut self, feed: Option<Feed>, inputs: Vec<Input>, outputs: &[(&str, &str, u32)]) -> Part {
        let ways: Vec<_> = outputs.iter().map(|(a, b, channel)| (*a, *b, (false, Moves::Channel(*channel), false))).collect();
        self.device(Some(Kind::Card(Card { feed, inputs, ..Card::default() })), &ways)
    }

    /// A supply from 230 V AC to 24 V DC.
    fn supply_24v(&mut self, input: [&str; 2], output: [&str; 2], amps: Option<f64>) -> Part {
        let supply = Supply {
            input: Some(input.map(|p| self.point(p))),
            input_volts: Some(230.0),
            output: output.map(|p| self.point(p)),
            output_volts: 24.0,
            output_dc: true,
            output_amps: amps,
            is_swapped: false,
        };
        self.device(Some(Kind::Supply(supply)), &[])
    }

    /// Marks two points + and -.
    fn mark(&mut self, plus: &str, minus: &str) {
        let marked = [self.point(plus), self.point(minus)];
        self.circuit.polarised.insert(marked);
    }

    fn tried(self) -> Bench {
        Bench { run: Run::new(self.circuit, Figures::default()), names: self.names }
    }
}

impl Bench {
    /// The volts of `a` over `b`, as a meter shows them.
    fn volts(&self, a: &str, b: &str) -> f64 {
        self.run.between(self.names[a], self.names[b]).map_or(0.0, Volts::size)
    }

    fn is_live(&self, name: &str) -> bool {
        self.run.is_live(self.names[name])
    }

    fn act(&mut self, act: Act) {
        self.run.act(act).unwrap();
    }

    /// Presses a button for a tenth of a second.
    fn push(&mut self, button: Part) {
        self.act(Act::Press(button));
        self.run.advance(100);
        self.act(Act::LetGo(button));
        self.run.advance(100);
    }

    fn state(&self, device: Part) -> State {
        self.run.state(device).unwrap()
    }

    fn is_closed(&self, device: Part, way: usize) -> bool {
        self.run.is_closed(device, way).unwrap()
    }

    /// Of every way of a device, whether it is closed.
    fn closed(&self, device: Part) -> Vec<bool> {
        (0..self.run.circuit().devices[device.0].ways.len()).map(|way| self.is_closed(device, way)).collect()
    }

    fn output(&mut self, device: Part, channel: u32, on: bool) {
        self.act(Act::Output { device, channel, on });
        self.run.advance(100);
    }

    fn amps(&self, wire: WireId) -> f64 {
        self.run.wire(wire).unwrap().amps()
    }

    fn of(&self, device: Part) -> Vec<What> {
        self.run.notices().iter().filter(|n| n.about == About::Device(device)).map(|n| n.what.clone()).collect()
    }

    fn notices(&self) -> &[Notice] {
        self.run.notices()
    }
}

#[track_caller]
fn near(is: f64, should: f64) {
    assert!((is - should).abs() <= 0.001 * should.abs().max(1.0), "{is} is not {should}");
}
