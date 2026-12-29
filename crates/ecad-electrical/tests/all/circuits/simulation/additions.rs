//! The steps that are offered for a thing.

use ecad_electrical::circuits::simulation::model::{Circuit, Figures, Hand, Kind, Names, Part, Thing};
use ecad_electrical::circuits::simulation::run::Run;
use ecad_electrical::circuits::simulation::script::{Runner, Script, steps_for};
use ecad_electrical::circuits::simulation::setup::Setup;

use super::engine::control::starter;
use super::engine::pump::pump;
use super::engine::values::a_loop;
use super::engine::whole::{emergency_stop, machine, star_delta};
use super::script::{Called, analogue, motor};

/// Every thing of a circuit, by a name of its own.
fn every(circuit: &Circuit) -> Called {
    let mut names = Called::default();
    let mut add = |name: String, thing: Thing| _ = names.0.insert(name, thing);
    circuit.wires.iter().enumerate().for_each(|(i, w)| add(format!("W{i}"), Thing::Wire(w.id)));
    (0..circuit.mains.len()).for_each(|i| add(format!("L{i}"), Thing::Mains(i)));
    let run = Run::new(circuit.clone(), Figures::default());
    for part in (0..circuit.devices.len()).map(Part) {
        add(format!("-D{}", part.0), Thing::Part(part));
        for n in 0..4 {
            let (output, input) = (Thing::Output(part, n), Thing::Input(part, n));
            if run.output(part, n).is_some() || run.value(output).is_some() {
                add(format!("-D{}:Q{n}", part.0), output);
            }
            if run.input(part, n).is_some() || run.value(input).is_some() {
                add(format!("-D{}:I{n}", part.0), input);
            }
        }
    }
    names
}

#[test]
fn every_step_that_is_offered_is_taken() {
    let circuits = [
        starter().bench.run.circuit().clone(),
        machine().0.run.circuit().clone(),
        star_delta(true).0.run.circuit().clone(),
        emergency_stop().0.run.circuit().clone(),
        a_loop().bench.run.circuit().clone(),
        pump().0.run.circuit().clone(),
    ];
    for circuit in &circuits {
        let (names, run) = (every(circuit), Run::new(circuit.clone(), Figures::default()));
        for (name, thing) in &names.0 {
            let steps = steps_for(&run, &names, *thing);
            let is_dead = matches!(thing, Thing::Part(p) if matches!(circuit.devices[p.0].kind, None | Some(Kind::Passthrough)));
            assert_eq!(steps.is_empty(), is_dead, "{name}");
            let said: Vec<String> = steps.iter().map(ToString::to_string).collect();
            assert!(said.iter().enumerate().all(|(i, s)| s.contains(name.as_str()) && !said[..i].contains(s)), "{said:?}");
            let script =
                Script { test: "x".into(), notes: None, repeat: 1, setup: Setup::default(), steps: steps.into_iter().map(Into::into).collect() };
            assert_eq!(Script::from_json(&script.to_json().unwrap()), Ok(script.clone()), "{name}");
            assert!(Runner::new(circuit, &Setup::default(), script, &names).is_ok(), "{name}");
        }
    }
}

fn said((circuit, names): &(Circuit, Called), name: &str) -> Vec<String> {
    let run = Run::new(circuit.clone(), Figures::default());
    steps_for(&run, names, names.find(name).unwrap()).iter().map(ToString::to_string).collect()
}

#[test]
fn the_best_comes_first_and_a_fault_last() {
    let on = motor();
    assert_eq!(
        said(&on, "-S2"),
        ["press -S2", "let go of -S2", "check -S2 is on within 200 ms", "check -S2 is off within 200 ms", "check -S2 has no notice within 200 ms"]
    );
    assert_eq!(said(&on, "-Q1")[..4], ["turn on -Q1", "turn off -Q1", "trip -Q1", "reset -Q1"]);
    let motor = said(&on, "-M1");
    assert_eq!(motor[2..4], ["check -M1 turns at more than 95 % within 2000 ms", "check -M1 turns at less than 5 % within 2000 ms"]);
    assert_eq!(motor[motor.len() - 3..], ["jam -M1", "burn out -M1", "mend -M1"]);
    let wire = said(&on, "W0");
    assert!(wire[0].starts_with("check W0 is on") && wire.ends_with(&["cut W0".into(), "mend W0".into()]), "{wire:?}");
    assert_eq!(said(&on, "L1").iter().rev().take(2).rev().collect::<Vec<_>>(), ["lose L1", "give back L1"]);

    let on = analogue();
    assert_eq!(
        said(&on, "-B1")[..4],
        ["set -B1 to 5", "ramp -B1 to 10 over 3000 ms", "check -B1 is above 9 within 200 ms", "check -B1 is below 1 within 200 ms"]
    );
    assert_eq!(
        said(&on, "%IW2"),
        ["check %IW2 is above 18.4 within 200 ms", "check %IW2 is below 5.6 within 200 ms", "force %IW2 to 12", "stop forcing %IW2"]
    );
}

#[test]
fn a_switch_that_turns_has_a_step_for_each_position() {
    let (b, [_, _, _, _, selector, ..]) = machine();
    let circuit = b.run.circuit();
    assert!(matches!(circuit.devices[selector.0].kind, Some(Kind::Hand(Hand::Turns { positions: 3 }))));
    let names = every(circuit);
    let steps = steps_for(&b.run, &names, Thing::Part(selector));
    let turns = steps.iter().filter(|s| s.to_string().starts_with("turn")).count();
    assert_eq!(turns, 3, "{steps:?}");
}
