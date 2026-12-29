//! The engine on circuits built by hand.

mod control;
mod figures;
mod power;
mod random;

use std::collections::BTreeMap;

use ecad_electrical::circuits::simulation::model::{
    Breaker, Circuit, Coil, Device, Figures, Hand, Kind, Load, Mains, MainsLine, Moves, Point, Rated, Shows, Supply, Volts, Way, Wire,
};
use ecad_electrical::circuits::simulation::run::{About, Act, Notice, Run, Source, State, What};
use ecad_model::{DeviceId, PotentialId, WireId};

/// A circuit being drawn, its points by name.
#[derive(Default)]
struct Drawing {
    circuit: Circuit,
    names: BTreeMap<String, Point>,
}

/// A circuit being tried, its points still by name.
struct Bench {
    run: Run,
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

    fn device(&mut self, kind: Option<Kind>, ways: &[(&str, &str, (bool, Moves, bool))]) -> DeviceId {
        let id = DeviceId(self.circuit.devices.len() as u128 + 1);
        let ways = ways.iter().map(|(a, b, (closed_at_rest, moves, power))| Way {
            ends: [self.point(a), self.point(b)],
            closed_at_rest: *closed_at_rest,
            moves: *moves,
            power: *power,
        });
        let ways = ways.collect();
        self.circuit.devices.push(Device { id, kind, ways, unknown: Vec::new() });
        id
    }

    fn load(&mut self, shows: Shows, ends: &[&str], rated: Rated) -> DeviceId {
        let ends = ends.iter().map(|e| self.point(e)).collect();
        self.device(Some(Kind::Load(Load { shows, ends, rated })), &[])
    }

    fn lamp(&mut self, a: &str, b: &str, volts: f64, amps: Option<f64>) -> DeviceId {
        self.load(Shows::Lights, &[a, b], rated(volts, amps))
    }

    fn breaker(&mut self, amps: f64, at_once: Option<f64>, poles: &[(&str, &str)]) -> DeviceId {
        let ways: Vec<_> = poles.iter().map(|(a, b)| (*a, *b, POLE)).collect();
        self.device(Some(Kind::Breaker(Breaker { rated: Some(amps), at_once, residual: false })), &ways)
    }

    fn hand(&mut self, hand: Hand, a: &str, b: &str, way: (bool, Moves, bool)) -> DeviceId {
        self.device(Some(Kind::Hand(hand)), &[(a, b, way)])
    }

    fn coil(&mut self, a: &str, b: &str, rated: Rated, ways: &[(&str, &str, (bool, Moves, bool))]) -> DeviceId {
        let ends = [self.point(a), self.point(b)];
        self.device(Some(Kind::Coil(Coil { ends, rated })), ways)
    }

    /// A supply from 230 V AC to 24 V DC.
    fn supply_24v(&mut self, input: [&str; 2], output: [&str; 2], amps: Option<f64>) -> DeviceId {
        let supply = Supply {
            input: input.map(|p| self.point(p)),
            input_volts: Some(230.0),
            output: output.map(|p| self.point(p)),
            output_volts: 24.0,
            output_dc: true,
            output_amps: amps,
        };
        self.device(Some(Kind::Supply(supply)), &[])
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
    fn push(&mut self, button: DeviceId) {
        self.act(Act::Press(button));
        self.run.advance(100);
        self.act(Act::LetGo(button));
        self.run.advance(100);
    }

    fn state(&self, device: DeviceId) -> State {
        self.run.state(device).unwrap()
    }

    fn amps(&self, wire: WireId) -> f64 {
        self.run.wire(wire).unwrap().amps()
    }

    fn of(&self, device: DeviceId) -> Vec<What> {
        self.run.notices().iter().filter(|n| n.about == About::Device(device)).map(|n| n.what).collect()
    }

    fn notices(&self) -> &[Notice] {
        self.run.notices()
    }
}

#[track_caller]
fn near(is: f64, should: f64) {
    assert!((is - should).abs() <= 0.001 * should.abs().max(1.0), "{is} is not {should}");
}
