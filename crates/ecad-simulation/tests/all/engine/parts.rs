//! A trial that works out only what a move can reach comes to the same as one that works out the whole circuit every time: volts, amps, states and
//! what is said, after each act and each step of time, in circuits and with moves made by chance.

use std::mem::discriminant;

use ecad_model::objects::behaviour::TimerFunction;
use ecad_model::objects::plc::AnalogSignal as S;
use ecad_simulation::model::{Drive, DriveSpeed, ReadsAt, Supply, Timer, ValueInput};
use ecad_simulation::run::Fault;

use super::random::{Dice, random};
use super::*;

/// How far two figures may be apart, as a part of the largest of their sort: the rounding of the calculation, and where a search of its own ends.
const ROUNDING: f64 = 1e-9;

/// Two trials of one circuit, of which the second works out all of it every time.
struct Two {
    name: String,
    cut: Run,
    whole: Run,
    steps: usize,
}

impl Two {
    fn of(name: String, circuit: Circuit) -> Two {
        let cut = Run::new(circuit, Figures::default());
        let whole = cut.clone().whole();
        let two = Two { name, cut, whole, steps: 0 };
        two.are_same("at first");
        two
    }

    fn act(&mut self, act: Act) {
        let done = [&mut self.cut, &mut self.whole].map(|run| run.act(act));
        assert_eq!(done[0], done[1], "{}: {act:?}", self.name);
        self.are_same(&format!("{act:?}"));
        // Each step by itself, as a wrong one may be put right by the next.
        for ms in [5, 5, 5, 5, 5, 20, 60] {
            for run in [&mut self.cut, &mut self.whole] {
                run.advance(ms);
            }
            self.are_same(&format!("{act:?} and time"));
        }
    }

    fn are_same(&self, after: &str) {
        let (a, b) = (&self.cut, &self.whole);
        let case = format!("{}, {after}, at {} ms", self.name, a.now_ms());
        let circuit = a.circuit();
        let figures = |run: &Run| -> [Vec<f64>; 2] {
            let volts = (0..circuit.points).flat_map(|p| {
                let v = run.volts(p);
                [v.ac[0], v.ac[1], v.dc]
            });
            let wires = circuit.wires.iter().filter_map(|w| run.wire(w.id));
            let ways = circuit.devices.iter().enumerate().flat_map(|(d, x)| (0..x.ways.len()).filter_map(move |w| run.way(Part(d), w)));
            let through = wires.chain(ways).flat_map(|c| [c.ac[0], c.ac[1], c.dc]);
            let drawn = (0..circuit.devices.len()).filter_map(|d| Some(run.drawn(Part(d))?.amps));
            [volts.collect(), through.chain(drawn).collect()]
        };
        for (what, (a, b)) in ["volts", "amps"].into_iter().zip(figures(a).into_iter().zip(figures(b))) {
            let most = b.iter().fold(1.0_f64, |most, x| most.max(x.abs()));
            assert_eq!(a.len(), b.len());
            for (i, (a, b)) in a.iter().zip(&b).enumerate() {
                assert!((a - b).abs() <= ROUNDING * most, "{case}: {what} {i}: {a} and not {b}");
            }
        }
        let stands = |run: &Run| -> Vec<_> {
            let of = |d: usize| {
                let ways = (0..circuit.devices[d].ways.len()).map(|w| run.is_closed(Part(d), w)).collect::<Vec<_>>();
                (run.state(Part(d)).map(|s| (discriminant(&s), s.is_on())), ways, run.drawn(Part(d)).map(|x| x.complete))
            };
            (0..circuit.devices.len()).map(of).collect()
        };
        assert_eq!(stands(a), stands(b), "{case}");
        let said = |run: &Run| run.notices().iter().map(|n| (n.at_ms, n.about, discriminant(&n.what))).collect::<Vec<_>>();
        assert_eq!(said(a), said(b), "{case}");
    }

    /// Does so many things to it, chosen by chance.
    fn move_about(&mut self, dice: &mut Dice, moves: usize) {
        let circuit = self.cut.circuit().clone();
        for _ in 0..moves {
            let device = Part(dice.throw(circuit.devices.len()));
            let source = if dice.throw(3) == 0 { Source::Supply(device) } else { Source::Mains(dice.throw(circuit.mains.len())) };
            let wire = (!circuit.wires.is_empty()).then(|| circuit.wires[dice.throw(circuit.wires.len())].id);
            let thing = Thing::Part(device);
            let act = match dice.throw(24) {
                0 => Act::Lose(source),
                1 | 2 => Act::GiveBack(source),
                3 | 4 => match wire {
                    Some(wire) => Act::Cut(wire),
                    None => continue,
                },
                5..=7 => match circuit.wires.iter().find(|w| self.cut.is_cut(w.id)) {
                    Some(wire) => Act::MendWire(wire.id),
                    None => continue,
                },
                8 => Act::Fail { thing, fault: [Fault::Welded, Fault::Jammed, Fault::BurntOut][dice.throw(3)] },
                9 => Act::Mend(thing),
                10 => Act::Trip(device),
                n => match &circuit.devices[device.0].kind {
                    Some(Kind::Hand(_)) => Act::Press(device),
                    Some(Kind::Breaker(_)) => Act::Switch { device, on: n % 4 != 0 },
                    Some(Kind::Card(card)) if !card.value_outputs.is_empty() => {
                        Act::Set { thing: Thing::Output(device, 0), to: dice.throw(100) as f64 / 10.0 }
                    }
                    _ => continue,
                },
            };
            self.act(act);
            self.steps += 1;
        }
    }
}

/// So many cells on one mains, one N and one 0 V. Each has a breaker, a power supply, a button with a relay, whose contacts switch a lamp on the
/// supply of the next cell and a motor on the mains, and a transformer with a lamp; some have a timer, a drive that a PLC sets, or an input.
/// `dice`: what joins cells across, by chance.
fn plant(cells: usize, mut dice: Option<&mut Dice>) -> Drawing {
    let mut d = Drawing::default();
    d.three_phases();
    let any = |dice: &mut Dice, names: &[&str]| format!("{} {}", names[dice.throw(names.len())], dice.throw(cells));
    for i in 0..cells {
        let of = |name: &str| format!("{name} {i}");
        let [fed, plus, fused, coil, lamp, motor, low, back] = ["F", "+", "P", "A", "S", "M", "T", "B"].map(of);
        let next = format!("+ {}", (i + 1) % cells);
        d.breaker(16.0, Some(10.0), &[("L1", &fed)]);
        d.supply_24v([&fed, "N"], [&plus, "0V"], Some(10.0));
        d.breaker(4.0, None, &[(&plus, &fused)]);
        d.hand(Hand::Stays, &fused, &coil, NO);
        d.coil(&coil, "0V", rated(24.0, Some(0.1)), &[(&next, &lamp, NO), ("L1", &motor, POLE)]);
        d.lamp(&lamp, "0V", 24.0, Some(0.3));
        d.lamp(&motor, "N", 230.0, Some(3.0));
        // Two in a row, with a button round the second.
        d.lamp(&fused, &back, 24.0, if i % 3 == 0 { None } else { Some(0.2) });
        d.lamp(&back, "0V", 24.0, Some(0.2));
        d.hand(Hand::Stays, &back, "0V", NO);
        // What a transformer gives follows its own mains, so its part is worked out again whenever that moves. A plant has a few of them.
        if i < 8 {
            let transformer = Supply {
                input: Some([&fed, "N"].map(|p| d.point(p))),
                input_volts: Some(230.0),
                output: [&low, "PE"].map(|p| d.point(p)),
                output_volts: 24.0,
                output_dc: false,
                output_amps: Some(4.0),
                is_swapped: false,
            };
            d.device(Some(Kind::Supply(transformer)), &[]);
            d.lamp(&low, "PE", 24.0, Some(0.5));
        }
        if i % 4 == 1 {
            let timed = Coil { ends: [&coil, "0V"].map(|p| d.point(p)), rated: rated(24.0, Some(0.05)) };
            let timer = Timer { coil: timed, function: TimerFunction::OnDelay, time_ms: Some(30) };
            let late = (false, Moves::AfterItsTime, false);
            d.device(Some(Kind::Timer(timer)), &[(&fused, &back, late)]);
        }
        if i % 4 == 2 {
            let input = d.input(0, &lamp, "0V");
            let feed = Feed { ends: [&fused, "0V"].map(|p| d.point(p)), rated: rated(24.0, Some(0.05)) };
            d.card(Some(feed), vec![input], &[]);
        }
        if i % 8 == 3 {
            let (out, amps) = (of("AO"), of("AI"));
            d.wire(&out, &amps);
            let feed = Feed { ends: [&fused, "0V"].map(|p| d.point(p)), rated: rated(24.0, Some(0.05)) };
            let given = ecad_simulation::model::ValueOutput { channel: 0, signal: S::Current4To20, ends: [&out, "0V"].map(|p| d.point(p)) };
            let read =
                ValueInput { channel: 1, signal: S::Current4To20, at: ReadsAt::Ends([&amps, "0V"].map(|p| d.point(p))), at_other_point: false };
            d.device(Some(Kind::Card(Card { feed: Some(feed), value_inputs: vec![read], value_outputs: vec![given], ..Card::default() })), &[]);
            let phases = ["U", "V", "W"].map(of);
            let drive = Drive {
                input: ["L1", "L2", "L3"].map(|p| d.point(p)).to_vec(),
                rated: rated(400.0, Some(5.0)),
                output: [0, 1, 2].map(|n| d.point(&phases[n])),
                output_volts: None,
                enable: Some([&lamp, "0V"].map(|p| d.point(p))),
                direction: None,
                safe_stop: Vec::new(),
                speed: DriveSpeed::Fixed(1.0),
                up_ms: Some(20),
                down_ms: Some(20),
            };
            d.device(Some(Kind::Drive(drive)), &[]);
            d.load(Shows::Turns, &[&phases[0], &phases[1], &phases[2]], rated(400.0, Some(3.5)));
        }
        if let Some(dice) = dice.as_deref_mut() {
            let ends = ["+", "P", "A", "S", "B"];
            match dice.throw(6) {
                0 => {
                    d.hand(Hand::Stays, &any(dice, &ends), &any(dice, &ends), [NO, NC][dice.throw(2)]);
                }
                1 => {
                    d.lamp(&any(dice, &ends), &any(dice, &ends), 24.0, Some(0.1));
                }
                2 => {
                    d.wire(&any(dice, &ends), &any(dice, &ends));
                }
                3 => {
                    d.coil(
                        &any(dice, &ends),
                        "0V",
                        rated(24.0, Some(0.1)),
                        &[(&any(dice, &ends), &any(dice, &ends), NO), ("L2", &any(dice, &["M"]), NC)],
                    );
                }
                4 => super::pulses::loose_relay(&mut d, i, [&fused, "0V"], &any(dice, &ends)),
                _ => {}
            }
        }
    }
    d.wire("PE", "N");
    d
}

/// Holds random circuits and random plants against a whole solve. How many moves were made.
fn hold_against_the_whole(seeds: std::ops::Range<u64>, most_cells: usize, moves: usize) -> usize {
    let mut made = 0;
    let mut worked_out = [0; 2];
    for seed in seeds {
        let mut dice = Dice(seed);
        let cells = 2 + dice.throw(most_cells);
        for (name, circuit) in [("random", random(seed)), ("plant", plant(cells, Some(&mut dice)).circuit)] {
            let mut two = Two::of(format!("{name} {seed}"), circuit);
            two.move_about(&mut dice, moves);
            made += two.steps;
            worked_out[0] += two.cut.worked_out();
            worked_out[1] += two.whole.worked_out();
        }
    }
    assert!(worked_out[0] * 2 < worked_out[1], "most of it is taken over: {worked_out:?}");
    made
}

#[test]
fn what_a_move_reaches_comes_to_the_same_as_the_whole_circuit() {
    let made = hold_against_the_whole(0..12, 12, 12);
    assert!(made > 100, "{made} moves");
}

#[test]
#[ignore = "slow: hundreds of circuits, each move worked out twice"]
fn what_a_move_reaches_comes_to_the_same_as_the_whole_circuit_in_many_more() {
    let made = hold_against_the_whole(1_000..1_300, 40, 40);
    println!("{made} moves");
    assert!(made > 10_000, "{made} moves");
}

/// How many nodes one press of a button in the middle takes, with all that follows from it, as it is and with the whole worked out each time.
fn costs(cells: usize) -> [u64; 2] {
    let Drawing { circuit, .. } = plant(cells, None);
    let buttons = circuit.devices.iter().enumerate().filter(|(_, d)| matches!(d.kind, Some(Kind::Hand(_))));
    let button = Part(buttons.map(|(i, _)| i).nth(cells / 2 * 2).unwrap());
    let run = Run::new(circuit, Figures::default());
    [run.clone(), run.whole()].map(|mut run| {
        run.advance(2_000);
        let before = (run.worked_out(), run.solved());
        run.act(Act::Press(button)).unwrap();
        run.advance(100);
        assert!(run.solved() - before.1 >= 2, "the button, and then the relay");
        run.worked_out() - before.0
    })
}

/// Sixteen times the plant costs a move no more nodes, and the whole of it sixteen times as many.
#[test]
fn a_move_costs_the_same_in_a_plant_of_any_size() {
    let all = [20, 80, 320].map(|cells| (cells, costs(cells)));
    println!("{all:?}");
    let [(_, small), _, (_, large)] = all;
    assert!(large[0] <= small[0] * 2, "{all:?}");
    assert!(large[1] >= small[1] * 8, "{all:?}");
}
