//! The steps that are offered for a thing.

use ecad_model::Word;
use ecad_model::objects::behaviour::{Spring, Springs};
use ecad_simulation::model::{Circuit, Figures, Hand, Kind, Names, Part, Thing};
use ecad_simulation::run::Run;
use ecad_simulation::script::{Action, Block, Group, Runner, Script, Step, Wrong, give, steps_for};
use ecad_simulation::setup::Setup;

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

fn circuits() -> [Circuit; 6] {
    [
        starter().bench.run.circuit().clone(),
        machine().0.run.circuit().clone(),
        star_delta(true).0.run.circuit().clone(),
        emergency_stop().0.run.circuit().clone(),
        a_loop().bench.run.circuit().clone(),
        pump().0.run.circuit().clone(),
    ]
}

#[test]
fn every_step_that_is_offered_is_taken() {
    for circuit in &circuits() {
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
        [
            "check %IW2 is above 18.4 within 200 ms",
            "check %IW2 is below 5.6 within 200 ms",
            "check %IW2 is under its range within 200 ms",
            "check %IW2 is over its range within 200 ms",
            "force %IW2 to 12",
            "stop forcing %IW2"
        ]
    );
}

#[test]
fn a_switch_that_turns_has_a_step_for_each_position() {
    let (b, [_, _, _, _, selector, ..]) = machine();
    let circuit = b.run.circuit();
    assert!(matches!(circuit.devices[selector.0].kind, Some(Kind::Hand(Hand::Turns { positions: 3, .. }))));
    let names = every(circuit);
    let steps = steps_for(&b.run, &names, Thing::Part(selector));
    let turns = |steps: &[Step]| steps.iter().filter(|s| s.to_string().starts_with("turn")).count();
    let lets_go = |steps: &[Step]| steps.iter().any(|s| matches!(s, Step::Do { action: Action::LetGo, .. }));
    assert_eq!((turns(&steps), lets_go(&steps)), (3, false), "{steps:?}");

    // One with a spring can be let go too.
    let mut circuit = circuit.clone();
    let springs = Springs::Back(vec![Spring { from: 2, to: 1 }]);
    circuit.devices[selector.0].kind = Some(Kind::Hand(Hand::Turns { positions: 3, rest: 0, springs }));
    let steps = steps_for(&Run::new(circuit, Figures::default()), &names, Thing::Part(selector));
    assert_eq!((turns(&steps), lets_go(&steps)), (3, true), "{steps:?}");
}

/// Whatever is offered for a thing is a block that fits it too, and each block fits something.
#[test]
fn there_is_a_block_for_every_step_and_it_fits_or_says_why_not() {
    let mut fitted = std::collections::BTreeSet::new();
    for circuit in &circuits() {
        let (names, run) = (every(circuit), Run::new(circuit.clone(), Figures::default()));
        for (name, thing) in &names.0 {
            let mut fits = std::collections::BTreeSet::new();
            for block in Block::ALL {
                match block.for_thing(&run, &names, *thing) {
                    Ok(step) => {
                        assert_eq!(Block::of(&step), *block, "{name}");
                        assert!(*block == Block::Wait || step.what().is_some_and(|what| what.name == *name), "{name}: {step}");
                        // It is the same once its slot is filled.
                        assert_eq!(give(&block.step(), &run, &names, *thing), Ok(step), "{name}");
                        fits.insert(*block);
                    }
                    Err(why) => assert!(matches!(why, Wrong::DoesNotFit(_) | Wrong::NotThen { .. }), "{name} {block:?}: {why}"),
                }
            }
            for step in steps_for(&run, &names, *thing) {
                assert!(fits.contains(&Block::of(&step)), "{name}: no block for {step}");
            }
            fitted.extend(fits);
        }
    }
    let never: Vec<&Block> = Block::ALL.iter().filter(|b| !fitted.contains(b)).collect();
    assert!(never.is_empty(), "{never:?}");
    assert!(Group::ALL.iter().all(|group| Block::ALL.iter().any(|b| b.group() == *group)));
}

#[test]
fn a_step_with_nothing_picked_waits_for_it_and_keeps_its_figures() {
    let (circuit, names) = analogue();
    let run = Run::new(circuit.clone(), Figures::default());
    let step = Block::SetTo.step();
    let script = Script { test: "x".into(), notes: None, repeat: 1, setup: Setup::default(), steps: vec![step.clone().into()] };
    assert_eq!(Script::from_json(&script.to_json().unwrap()), Ok(script.clone()), "it is kept as it is");
    let refused = Runner::new(&circuit, &Setup::default(), script, &names).unwrap_err().to_string();
    assert_eq!(refused, "step 1: nothing is picked for this step yet");
    let (sensor, input) = (names.find("-B1").unwrap(), names.find("%IW2").unwrap());
    let set = give(&step, &run, &names, sensor).unwrap();
    assert_eq!(set.to_string(), "set -B1 to 5");
    assert!(give(&step, &run, &names, input).is_err(), "an input is not set");
    // 9 bar is a value of the sensor and of the input: it stays.
    let above = give(&Block::ValueAbove.step(), &run, &names, sensor).unwrap();
    assert_eq!(give(&above, &run, &names, input).unwrap().to_string(), "check %IW2 is above 9 within 200 ms");
}
