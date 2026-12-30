//! What a trial keeps of its circuit's shape gives the same as when it is worked out anew, whatever happens to the circuit.

use std::collections::BTreeSet;

use ecad_model::objects::behaviour::TimerFunction;
use ecad_model::objects::plc::AnalogSignal as S;
use ecad_simulation::model::{Drive, DriveSpeed};
use ecad_simulation::run::{Fault, Trip};
use ecad_simulation::solve::{Solution, solve};

use super::control::starter;
use super::whole::{emergency_stop, machine, star_delta};
use super::*;

/// A motor on a drive, which is fed over a breaker and set by an output of a PLC: its three wires to the motor can be cut.
fn on_a_drive() -> Bench {
    let mut d = Drawing::default();
    d.three_phases();
    d.supply_24v(["L1", "N"], ["+", "-"], Some(5.0));
    d.breaker(16.0, Some(10.0), &[("L1", "Q 2"), ("L2", "Q 4"), ("L3", "Q 6")]);
    d.hand(Hand::Stays, "+", "enable", NO);
    d.hand(Hand::Stays, "+", "back", NO);
    let drive = Drive {
        input: ["Q 2", "Q 4", "Q 6"].map(|p| d.point(p)).to_vec(),
        rated: rated(400.0, Some(5.0)),
        output: ["U", "V", "W"].map(|p| d.point(p)),
        output_volts: None,
        enable: Some(["enable", "-"].map(|p| d.point(p))),
        direction: Some(["back", "-"].map(|p| d.point(p))),
        safe_stop: Vec::new(),
        speed: DriveSpeed::Signal { signal: S::Voltage0To10, ends: ["AI", "-"].map(|p| d.point(p)) },
        up_ms: Some(20),
        down_ms: Some(20),
    };
    d.device(Some(Kind::Drive(drive)), &[("+", "ready", NO)]);
    d.lamp("ready", "-", 24.0, None);
    d.gives(S::Voltage0To10, ["AO", "-"]);
    d.wire("AO", "AI");
    for (a, b) in [("U", "M U"), ("V", "M V"), ("W", "M W")] {
        d.wire(a, b);
    }
    d.load(Shows::Turns, &["M U", "M V", "M W"], rated(400.0, Some(3.5)));
    d.tried()
}

/// The circuits of the other tests, and random ones that have a voltage and little enough in them to try all of it.
fn circuits() -> Vec<(String, Run)> {
    let made = [
        ("starter", starter().bench),
        ("reversing", power::reversing().0),
        ("machine", machine().0),
        ("star delta", star_delta(true).0),
        ("star delta, wrong", star_delta(false).0),
        ("emergency stop", emergency_stop().0),
        ("pump", pump::pump().0),
        ("latching", coils::latching().0),
        ("timer", coils::timer(TimerFunction::OnDelay, Some(20)).0),
        ("six ends", windings::motor(400.0, ["L1", "L2", "L3", "L2", "L3", "L1"]).0),
        ("loop", values::a_loop().bench),
        ("fed transmitter", values::fed(S::Current4To20).0),
        ("current output", values::output_to_input(S::Current4To20, ["I", "I -"]).0),
        ("voltage output", values::output_to_input(S::Voltage0To10, ["I -", "I"]).0),
        ("thermometer", values::thermometer(S::Pt100, "-50..150 °C").0),
        ("drive", on_a_drive()),
    ];
    let random = [4, 6, 18, 22, 37].map(|seed| (format!("random {seed}"), Run::new(random::random(seed), Figures::default())));
    made.into_iter().map(|(name, bench)| (name.to_string(), bench.run)).chain(random).collect()
}

/// Does all that can be done to a circuit, and shows it after each act and each step of time.
fn try_all(run: &mut Run, mut see: impl FnMut(&Run)) {
    let mut act = |run: &mut Run, act: Act| {
        // What cannot be done to a device of this kind changes nothing.
        if run.act(act).is_ok() {
            see(run);
            run.advance_with(10, &mut see);
        }
    };
    let parts: Vec<Part> = (0..run.circuit().devices.len()).map(Part).collect();
    let mains: Vec<Source> = (0..run.circuit().mains.len()).map(Source::Mains).collect();
    let wires: Vec<WireId> = run.circuit().wires.iter().map(|w| w.id).collect();
    for &device in &parts {
        act(run, Act::Press(device));
        act(run, Act::Sense { device, on: true });
        act(run, Act::Turn { device, position: 2 });
        act(run, Act::Output { device, channel: 0, on: true });
        for thing in [Thing::Part(device), Thing::Output(device, 0)] {
            if let Some(takes) = run.circuit().takes(thing) {
                act(run, Act::Set { thing, to: (takes.low + takes.high) / 2.0 });
            }
        }
    }
    for wire in wires {
        act(run, Act::Cut(wire));
        act(run, Act::MendWire(wire));
    }
    for source in mains.iter().copied().chain(parts.iter().map(|p| Source::Supply(*p))) {
        act(run, Act::Lose(source));
        act(run, Act::GiveBack(source));
    }
    for &device in &parts {
        for fault in [Fault::Welded, Fault::CoilStuck, Fault::Jammed, Fault::BurntOut, Fault::Under, Fault::Over] {
            for thing in [Thing::Part(device), Thing::Output(device, 0)] {
                act(run, Act::Fail { thing, fault });
                // A contact that is welded or stuck shows when its coil is to move.
                mains.iter().for_each(|source| act(run, Act::Lose(*source)));
                mains.iter().for_each(|source| act(run, Act::GiveBack(*source)));
                act(run, Act::Mend(thing));
            }
        }
        act(run, Act::Trip(device));
        act(run, Act::Reset(device));
        act(run, Act::Switch { device, on: true });
        act(run, Act::LetGo(device));
    }
}

/// A trial's solves on what it keeps, beside the same on a shape worked out anew; each goes on from its own last one.
#[derive(Default)]
struct Both {
    kept: Option<Solution>,
    anew: Option<Solution>,
    steps: usize,
}

impl Both {
    /// Solves how `run` stands now in both ways. They are the same to the last digit: a number is written so that no two are written alike.
    fn see(&mut self, name: &str, run: &Run) {
        let kept = run.solve_from(self.kept.as_ref());
        let anew = solve(run.circuit(), &run.setting(), self.anew.as_ref());
        assert_eq!(format!("{kept:?}"), format!("{anew:?}"), "{name}, step {}, at {} ms", self.steps, run.now_ms());
        (self.kept, self.anew) = (Some(kept), Some(anew));
        self.steps += 1;
    }
}

#[test]
fn a_solve_on_what_is_kept_is_the_same_as_one_made_anew() {
    for (name, mut run) in circuits() {
        let mut both = Both::default();
        let mut moved = BTreeSet::new();
        try_all(&mut run, |run| {
            both.see(&name, run);
            moved.insert(format!("{:?}", run.setting()));
        });
        // Some of the random ones have nothing in them that can be worked.
        assert!(moved.len() > 1, "{name}: nothing changed in {} steps", both.steps);
    }
}

#[test]
fn every_change_counts_in_one_run() {
    let mut d = Drawing::default();
    let mains = d.one_phase();
    let breaker = d.breaker(10.0, Some(5.0), &[("L", "a")]);
    let wire = d.wire("a", "b");
    let switch = d.hand(Hand::Stays, "b", "A1", NO);
    let relay = d.coil("A1", "N", rated(230.0, Some(0.05)), &[("b", "c", NO)]);
    let lamp = d.lamp("c", "N", 230.0, Some(1.0));
    let supply = d.supply_24v(["b", "N"], ["+", "-"], Some(5.0));
    let low = d.lamp("+", "-", 24.0, Some(0.5));
    let short = d.hand(Hand::Stays, "a", "N", NO);
    let mut b = d.tried();
    let mut both = Both::default();
    let mut after = |b: &mut Bench, act: Act, lit: [bool; 2], why: &str| {
        b.act(act);
        both.see(why, &b.run);
        b.run.advance_with(100, |run| both.see(why, run));
        assert_eq!([lamp, low].map(|x| b.state(x) == State::Lit), lit, "{why}");
    };
    after(&mut b, Act::Press(switch), [true, true], "switched on");
    let amps = b.amps(wire);

    after(&mut b, Act::Cut(wire), [false, false], "the wire is cut");
    assert_eq!((b.amps(wire), b.is_live("a"), b.is_live("b")), (0.0, true, false));
    after(&mut b, Act::MendWire(wire), [true, true], "the wire is whole");
    near(b.amps(wire), amps);

    after(&mut b, Act::Lose(Source::Supply(supply)), [true, false], "the supply is lost");
    after(&mut b, Act::GiveBack(Source::Supply(supply)), [true, true], "the supply is back");
    after(&mut b, Act::Lose(mains), [false, false], "the mains is lost");
    after(&mut b, Act::GiveBack(mains), [true, true], "the mains is back");

    after(&mut b, Act::Fail { thing: Thing::Part(relay), fault: Fault::Welded }, [true, true], "welded");
    after(&mut b, Act::Press(switch), [true, true], "the welded contact stays closed");
    after(&mut b, Act::Mend(Thing::Part(relay)), [false, true], "it lets go");
    after(&mut b, Act::Fail { thing: Thing::Part(relay), fault: Fault::CoilStuck }, [false, true], "stuck");
    after(&mut b, Act::Press(switch), [false, true], "the stuck contact stays open");
    near(b.volts("A1", "N"), 230.0);
    after(&mut b, Act::Mend(Thing::Part(relay)), [true, true], "it pulls in");

    after(&mut b, Act::Press(short), [false, false], "shorted");
    assert!(matches!(b.of(breaker)[..], [What::Tripped(Trip::Short { .. })]), "{:?}", b.of(breaker));
    after(&mut b, Act::Press(short), [false, false], "the breaker stays tripped");
    after(&mut b, Act::Switch { device: breaker, on: true }, [true, true], "the breaker is on again");
    near(b.amps(wire), amps);
}
