//! The demo project tried whole: a pump started and stopped by buttons or by a PLC, with two lamps that say which.

use std::collections::BTreeMap;

use ecad_electrical::circuits::simulation::model::{Figures, Names, Part, Thing, Unknown};
use ecad_electrical::circuits::simulation::names::Named;
use ecad_electrical::circuits::simulation::read::{Assumed, Read, read, read_with};
use ecad_electrical::circuits::simulation::run::{Act, Run, State};
use ecad_mcp::{EcadMcp, Options, demo};
use ecad_model::Document;
use ecad_model::connectivity::supply::Supply;
use ecad_model::geometry::units::Volts;

/// What is typed for a trial where the project does not say it.
const INCOMING: Assumed =
    Assumed { incoming: Some(Supply::Ac3 { line_to_line: Volts(400.0), line_to_neutral: Some(Volts(230.0)), frequency: None }) };

fn on_the_demo(test: impl FnOnce(&Document)) {
    after(&[], test);
}

/// The demo after these further commands.
fn after(more: &[&str], test: impl FnOnce(&Document)) {
    let mut mcp = EcadMcp::in_memory("demo", 0xDE30, Options { write: true, agent: None }).unwrap();
    demo::run(&mut mcp, demo::COMMANDS).unwrap_or_else(|e| panic!("{e}"));
    demo::run(&mut mcp, &more.join("\n")).unwrap_or_else(|e| panic!("{e}"));
    let doc = mcp.with_session(|s, p| p.read(s, |p, _| p.ledger.document().clone())).unwrap().unwrap();
    test(&doc);
}

/// The demo being tried, its things by name.
struct Tried {
    names: Named,
    run: Run,
}

impl Tried {
    fn of(doc: &Document, read: &Read) -> Tried {
        let mut run = Run::new(read.circuit.clone(), Figures::default());
        run.advance(100);
        Tried { names: Named::of(doc, read), run }
    }

    fn part(&self, name: &str) -> Part {
        let Some(Thing::Part(part)) = self.names.find(name) else { panic!("no device {name}") };
        part
    }

    fn act(&mut self, act: Act) {
        self.run.act(act).unwrap();
        self.run.advance(1_500);
    }

    fn push(&mut self, name: &str) {
        let button = self.part(name);
        self.act(Act::Press(button));
        self.act(Act::LetGo(button));
    }

    fn switch(&mut self, name: &str, on: bool) {
        let device = self.part(name);
        self.act(Act::Switch { device, on });
    }

    fn states<const N: usize>(&self, names: [&str; N]) -> [State; N] {
        names.map(|n| self.run.state(self.part(n)).unwrap())
    }

    /// The contactor, the pump, the lamp that says it runs, and the one that says it does not.
    fn pump(&self) -> [State; 4] {
        self.states(["-K01", "-M01", "-H01", "-H02"])
    }
}

const RUNS: [State; 4] = [State::PulledIn, State::Turning { forward: true, speed: 1.0 }, State::Lit, State::Off];
const STANDS: [State; 4] = [State::Off, State::Off, State::Off, State::Lit];
const DEAD: [State; 4] = [State::Off; 4];

/// The demo without what it says of its incoming supply.
#[test]
fn nothing_feeds_it_until_a_supply_is_said_or_assumed() {
    after(&[r#"{"command": "setdefault", "params": {"key": "wiring.incoming_supply", "value": "none"}}"#], |doc| {
        let plain = read(doc);
        let lines = plain.unfed.iter().map(|p| doc.settings().wiring.potential_name(*p)).collect::<Vec<_>>();
        assert_eq!((plain.circuit.mains.len(), lines), (0, ["L1", "L2", "L3"].map(String::from).to_vec()));
        let mut dead = Tried::of(doc, &plain);
        dead.push("-S02");
        assert_eq!(dead.pump(), DEAD);

        let read = read_with(doc, &INCOMING);
        let mains = read.circuit.mains.iter().map(|m| m.lines.iter().map(|l| doc.settings().wiring.potential_name(l.potential)).collect::<Vec<_>>());
        assert_eq!(mains.collect::<Vec<_>>(), [["L1", "L2", "L3", "N"].map(String::from).to_vec()]);
        assert!(read.unfed.is_empty());
    });
    // As it is, the project says it: nothing has to be asked.
    on_the_demo(|doc| {
        let read = read(doc);
        assert!(read.unfed.is_empty() && read.supposed.is_empty());
        let mut t = Tried::of(doc, &read);
        t.push("-S02");
        assert_eq!(t.pump(), RUNS);
    });
}

#[test]
fn the_pump_of_the_demo_starts_holds_and_stops() {
    on_the_demo(|doc| {
        let read = read_with(doc, &INCOMING);
        let running = || {
            let mut t = Tried::of(doc, &read);
            assert_eq!((t.states(["-G01"]), t.pump()), ([State::On], STANDS));
            t.push("-S02");
            assert_eq!(t.pump(), RUNS);
            t
        };
        let mut t = running();
        assert!(t.run.notices().is_empty(), "{:?}", t.run.notices());
        t.push("-S01");
        assert_eq!(t.pump(), STANDS);

        // The overload relay stops it, and it does not start again by itself.
        let mut t = running();
        let overload = t.part("-F11");
        t.act(Act::Trip(overload));
        assert_eq!(t.pump(), STANDS);
        t.act(Act::Reset(overload));
        assert_eq!(t.pump(), STANDS);

        // Everything is behind the main switch, the control circuit too.
        for name in ["-Q01", "-Q02"] {
            let mut t = running();
            t.switch(name, false);
            assert_eq!((t.states(["-G01"]), t.pump()), ([State::Off], DEAD), "{name}");
            t.switch(name, true);
            assert_eq!(t.pump(), STANDS, "{name}");
        }
        // The lamp that says the pump stands is not behind the breaker of the control circuit.
        let mut t = running();
        t.switch("-Q03", false);
        assert_eq!(t.pump(), STANDS);
        // The motor breaker leaves the contactor in.
        let mut t = running();
        t.switch("-Q11", false);
        assert_eq!(t.pump(), [State::PulledIn, State::Off, State::Lit, State::Off]);
    });
}

#[test]
fn what_the_demo_does_not_say_is_known() {
    on_the_demo(|doc| {
        let read = read_with(doc, &INCOMING);
        let names = Named::of(doc, &read);
        let devices = read.circuit.devices.iter().enumerate();
        let unknown: BTreeMap<String, Vec<Unknown>> =
            devices.filter(|(_, d)| !d.unknown.is_empty()).map(|(i, d)| (names.name(Thing::Part(Part(i))), d.unknown.clone())).collect();
        // Every device has its ratings.
        assert_eq!(unknown, BTreeMap::new());
        assert!(read.circuit.devices.iter().all(|d| d.kind.is_some()));
        // Every thing of it has a name of its own, that leads back to it.
        let parts = (0..read.circuit.devices.len()).map(|i| Thing::Part(Part(i)));
        let wires = read.circuit.wires.iter().map(|w| Thing::Wire(w.id));
        for thing in parts.chain(wires).chain([Thing::Mains(0)]) {
            assert_eq!(names.find(&names.name(thing)), Some(thing), "{}", names.name(thing));
        }
    });
}
