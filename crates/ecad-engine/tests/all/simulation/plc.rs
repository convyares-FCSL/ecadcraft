//! A trial joined to a PLC in memory: which channel is which variable, what goes over, and what happens when either side stops.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use ecad_engine::simulation::drawn::Drawn;
use ecad_engine::simulation::plc::channels::{Direction, Offer, PlcChannel, PlcNames, Row, Stands, listed, rows};
use ecad_engine::simulation::plc::scale::{NoScale, Scale};
use ecad_engine::simulation::plc::{Join, LinkState, NotJoined, Own};
use ecad_engine::simulation::{NotDone, Trial};
use ecad_model::DeviceId;
use ecad_plc_link::address::Approved;
use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::plan::Timing;
use ecad_plc_link::plc::{CycleNames, PlcState, Trouble};
use ecad_plc_link::session::End;
use ecad_plc_link::value::{Value, ValueType};
use ecad_simulation::held::Kept;
use ecad_simulation::model::Thing;
use ecad_simulation::run::{Act, Fault};
use ecad_simulation::script::Script;
use ecad_simulation::signals::Side;
use serde_json::json;

use crate::common::{H, id};

/// A slice of real time that is never over.
const WHOLE: Duration = Duration::MAX;
const TIMING: Timing = Timing { round: Duration::from_millis(100), state: Duration::from_millis(100), again: Duration::from_millis(100) };

/// Two digital outputs and two inputs, the first output wired to the first input; a pressure transmitter on an input of 4 to 20 mA, and an
/// output of 0 to 10 V wired back to an input for that.
struct Rig {
    h: H,
    time: FakeTime,
    plc: FakePlc,
    outputs: DeviceId,
    inputs: DeviceId,
    values_in: DeviceId,
    values_out: DeviceId,
    transmitter: DeviceId,
}

fn channel(h: &mut H, slot: DeviceId, channel: u32, said: serde_json::Value) {
    let mut params = json!({"slot": slot.hex(), "channel": channel});
    params.as_object_mut().unwrap().extend(said.as_object().unwrap().clone());
    h.run("plcchannel", params).unwrap();
}

impl Rig {
    fn drawn(seed: u64) -> Rig {
        let mut h = H::new(seed);
        let run = |h: &mut H, cmd: &str, params: serde_json::Value| h.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        let card = |h: &mut H, symbol: &str, at: [f64; 2], turned: u32, slot: u32, rows: &str| -> DeviceId {
            let placed = run(h, "place", json!({"symbol": symbol, "at": at, "rotation": turned, "node": "-N11", "slot_number": slot}));
            let device: DeviceId = id(&placed, "device");
            run(h, "setprop", json!({"device": device.hex(), "key": "plc.channels", "value": "2"}));
            run(h, "plcterminals", json!({"slot": device.hex(), "rows": rows}));
            device
        };
        let feed = |h: &mut H, name: &str, x: f64, from: f64, to: f64| {
            let turned = if from > to { 180 } else { 0 };
            run(h, "place", json!({"symbol": "continuation", "at": [x, from], "rotation": turned, "name": name}));
            run(h, "wire", json!({"points": [[x, from], [x, to]]}));
        };
        run(&mut h, "place", json!({"symbol": "plccpu", "at": [50, 220], "tag": "N11"}));
        let digital = "1;signal;0\n2;signal;1\nM;common;0-1\nL+;supply in;0-1;24V";
        let outputs = card(&mut h, "plcdq", [165.0, 230.0], 180, 1, digital);
        let inputs = card(&mut h, "plcdi", [340.0, 125.0], 0, 2, digital);
        for (n, x) in [(0, 110), (1, 135)] {
            run(&mut h, "place", json!({"symbol": "chdq", "at": [x, 210], "device": outputs.hex(), "channel": n, "rotation": 180, "mirror": true}));
            run(&mut h, "place", json!({"symbol": "chdi", "at": [x, 145], "device": inputs.hex(), "channel": n}));
        }
        run(&mut h, "wire", json!({"points": [[110, 205], [110, 150]]}));
        for (name, x, from, to) in
            [("24V", 175.0, 185.0, 205.0), ("0V", 155.0, 185.0, 205.0), ("24V", 330.0, 170.0, 150.0), ("0V", 350.0, 170.0, 150.0)]
        {
            feed(&mut h, name, x, from, to);
        }
        run(&mut h, "newpage", json!({"title": "Values"}));
        let analogue = "M;common;0-1\nL+;supply in;0-1;24V";
        let values_in = card(&mut h, "plcai", [290.0, 125.0], 0, 3, analogue);
        channel(&mut h, values_in, 0, json!({"signal": "4..20 mA", "range": "0..10 bar"}));
        channel(&mut h, values_in, 1, json!({"signal": "0..10 V"}));
        for (n, x) in [(0, 130), (1, 230)] {
            run(&mut h, "place", json!({"symbol": "chai", "at": [x, 145], "device": values_in.hex(), "channel": n}));
        }
        let values_out = card(&mut h, "plcao", [250.0, 240.0], 180, 4, analogue);
        channel(&mut h, values_out, 0, json!({"signal": "0..10 V"}));
        run(&mut h, "place", json!({"symbol": "chao", "at": [210, 220], "device": values_out.hex(), "channel": 0, "rotation": 180, "mirror": true}));
        for x in [200, 220] {
            run(&mut h, "wire", json!({"points": [[x, 215], [x, 150]]}));
        }
        let transmitter: DeviceId = id(&run(&mut h, "place", json!({"symbol": "pressuretx", "at": [165, 210], "tag": "B11"})), "device");
        for (key, value) in [("rating.signal", "4..20 mA"), ("rating.range", "0..10 bar"), ("rating.supply", "24 V DC")] {
            run(&mut h, "setprop", json!({"device": transmitter.hex(), "key": key, "value": value}));
        }
        run(&mut h, "wire", json!({"points": [[160, 205], [160, 150]]}));
        for (name, x, from, to) in [
            ("24V", 160.0, 245.0, 215.0),
            ("0V", 240.0, 195.0, 215.0),
            ("24V", 260.0, 195.0, 215.0),
            ("24V", 280.0, 170.0, 150.0),
            ("0V", 300.0, 170.0, 150.0),
        ] {
            feed(&mut h, name, x, from, to);
        }
        let time = FakeTime::new();
        let plc = FakePlc::new(&time);
        Rig { h, time, plc, outputs, inputs, values_in, values_out, transmitter }
    }

    /// Every channel but the second digital input has a variable, which the PLC has. The trial runs.
    fn named(seed: u64) -> Rig {
        let mut rig = Rig::drawn(seed);
        for (slot, n, text, variable) in [
            (rig.outputs, 0, "Pump on", "G.doPumpOn"),
            (rig.outputs, 1, "Fault", "G.doFault"),
            (rig.inputs, 0, "Pump runs", "G.diPumpRuns"),
            (rig.values_in, 0, "Pressure", "G.aiPressure"),
            (rig.values_in, 1, "Setpoint back", "G.rSetpointBack"),
            (rig.values_out, 0, "Setpoint", "G.aoSetpoint"),
        ] {
            channel(&mut rig.h, slot, n, json!({"text": text, "plc_variable": variable}));
        }
        channel(&mut rig.h, rig.inputs, 1, json!({"text": "Level high"}));
        for name in ["G.doPumpOn", "G.doFault", "G.diPumpRuns"] {
            rig.plc.add(name, Value::Bool(false));
        }
        rig.plc.add("G.aiPressure", Value::Int(0));
        rig.plc.add("G.rSetpointBack", Value::Real(0.0));
        rig.plc.add("G.aoSetpoint", Value::Int(0));
        rig.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
        rig
    }

    /// [`Rig::named`], joined and working.
    fn joined(seed: u64) -> Rig {
        let mut rig = Rig::named(seed);
        rig.join(|_| {}).unwrap();
        rig.turns(2);
        assert_eq!(rig.state(), LinkState::Working);
        rig
    }

    fn join(&mut self, with: impl FnOnce(&mut Join)) -> Result<(), NotJoined> {
        const ADDRESS: &str = "10.0.0.1.1.1:851";
        let to = Approved::by_person(ADDRESS.parse().unwrap(), ADDRESS).unwrap();
        let mut join = Join { timing: TIMING, time: Box::new(self.time.clone()), ..Join::new(Box::new(self.plc.clone()), to) };
        with(&mut join);
        self.h.cfg(|p| p.join_plc(join))
    }

    fn trial<R>(&mut self, f: impl FnOnce(&mut Trial) -> R) -> R {
        self.h.cfg(|p| f(p.trial_mut().unwrap()))
    }

    fn state(&mut self) -> LinkState {
        self.trial(|t| t.plc_status().unwrap().state)
    }

    /// A frame of 100 ms, without waiting for the PLC. Whether time passed for the circuit.
    fn frame(&mut self) -> bool {
        self.trial(|t| t.advance_within(100.0, WHOLE))
    }

    /// Rounds of the link with a frame after each.
    fn turns(&mut self, count: usize) {
        for _ in 0..count {
            assert!(self.time.step());
            self.frame();
        }
    }

    fn thing(&mut self, id: Kept) -> Thing {
        self.trial(|t| t.thing_of(&id)).unwrap()
    }

    fn pump(&mut self) -> Thing {
        let device = self.outputs;
        self.thing(Kept::Output { device, channel: 0 })
    }

    fn setpoint(&mut self) -> Thing {
        let device = self.values_out;
        self.thing(Kept::Output { device, channel: 0 })
    }

    /// Whether the first digital output is set in the drawing.
    fn is_pump_on(&mut self) -> bool {
        let Thing::Output(part, channel) = self.pump() else { panic!("an output") };
        self.trial(|t| t.run().output(part, channel)).unwrap()
    }

    fn setpoint_volts(&mut self) -> f64 {
        let thing = self.setpoint();
        self.trial(|t| t.run().set_to(thing)).unwrap()
    }

    fn act(&mut self, act: Act) -> Result<(), NotDone> {
        self.trial(|t| t.act(act))
    }

    fn has(&self, name: &str) -> Value {
        self.plc.value(name).unwrap()
    }

    /// How the last link ended.
    fn end(&mut self) -> Option<End> {
        let ending = self.h.p(|p| p.plc_ending().cloned()).unwrap();
        ending.wait(Duration::from_secs(20))
    }

    fn rows(&mut self) -> Vec<Row> {
        let names = PlcNames::of(self.names());
        rows(&self.channels(), Some(&names), &BTreeSet::new())
    }

    fn channels(&mut self) -> Vec<PlcChannel> {
        Drawn::new(self.h.p(|p| p.ledger.shared()), None, &[]).plc_channels()
    }

    /// The names the PLC has, as a link lists them.
    fn names(&mut self) -> Arc<[ecad_plc_link::plc::Variable]> {
        use ecad_plc_link::plc::PlcDriver;
        let to = Approved::by_person("10.0.0.1.1.1:851".parse().unwrap(), "10.0.0.1.1.1:851").unwrap();
        self.plc.connect(&to).unwrap().names().unwrap().into()
    }
}

fn on(value: bool) -> Value {
    Value::Bool(value)
}

/// The words of each row: its address, its text and how it stands.
fn told(rows: &[Row]) -> Vec<(String, Stands)> {
    rows.iter().map(|row| (row.channel.address.clone().unwrap_or_default(), row.stands.clone())).collect()
}

#[test]
fn the_channels_are_listed_with_what_the_drawing_says_of_them() {
    let mut rig = Rig::named(0x71);
    let all = rig.channels();
    let said: Vec<_> = all.iter().map(|c| (c.address.as_deref().unwrap(), c.text.as_deref().unwrap(), c.variable.as_deref(), c.direction)).collect();
    use Direction::{FromPlc, ToPlc};
    assert_eq!(
        said,
        [
            ("Q0.0", "Pump on", Some("G.doPumpOn"), FromPlc),
            ("Q0.1", "Fault", Some("G.doFault"), FromPlc),
            ("I0.0", "Pump runs", Some("G.diPumpRuns"), ToPlc),
            ("I0.1", "Level high", None, ToPlc),
            ("IW2", "Pressure", Some("G.aiPressure"), ToPlc),
            ("IW4", "Setpoint back", Some("G.rSetpointBack"), ToPlc),
            ("QW2", "Setpoint", Some("G.aoSetpoint"), FromPlc),
        ]
    );
    assert_eq!(all[4].signal.label(), "4..20 mA");
    assert_eq!(all[4].range.as_ref().map(ToString::to_string).as_deref(), Some("0..10 bar"));
    assert_eq!(all[4].span.as_ref().map(ToString::to_string).as_deref(), Some("4..20 mA"));
    assert_eq!(rig.h.p(|p| p.trial().unwrap().plc_channels(p)), all, "a trial has the same");
}

#[test]
fn each_channel_says_how_it_stands_with_the_names_of_the_plc() {
    let mut rig = Rig::named(0x72);
    let offline = rows(&rig.channels(), None, &BTreeSet::new());
    assert!(offline.iter().all(|row| row.stands == if row.channel.variable.is_some() { Stands::NotChecked } else { Stands::NoName }));

    rig.plc.add("G.aiPressure", Value::Bool(false));
    rig.plc.add_constant("G.rSetpointBack", Value::Real(1.0));
    rig.plc.add_not_usable("G.aoSetpoint", "STRING(80)", 81);
    rig.plc.remove("G.doFault");
    let does_not_fit = |found: &str| Stands::DoesNotFit { found: found.to_owned() };
    let expected = [
        ("Q0.0", Stands::Matched(ValueType::Bool)),
        ("Q0.1", Stands::Missing),
        ("I0.0", Stands::Matched(ValueType::Bool)),
        ("I0.1", Stands::NoName),
        ("IW2", does_not_fit("BOOL")),
        ("IW4", Stands::Constant),
        ("QW2", does_not_fit("STRING(80)")),
    ];
    assert_eq!(told(&rig.rows()), expected.map(|(address, stands)| (address.to_owned(), stands)));
}

#[test]
fn a_list_has_every_channel_and_holds_its_name_against_the_plc_whether_a_circuit_has_it_or_not() {
    let mut rig = Rig::named(0x90);
    let of_circuit = rig.rows();
    rig.plc.add("G.diLevelHigh", on(false));
    let names = PlcNames::of(rig.names());
    let inputs = rig.inputs;
    let all = rig.h.p(|p| listed(p.ledger.document()));
    assert!(all.iter().any(|channel| channel.text.is_none() && channel.variable.is_none()), "spare ones too");
    for row in of_circuit {
        let same = all.iter().find(|channel| channel.id == row.channel.id).unwrap();
        assert_eq!((names.stands(same), &same.variable, &same.address), (row.stands, &row.channel.variable, &row.channel.address));
    }
    let given = |all: &[PlcChannel], off: &BTreeSet<Kept>| {
        let found = names.suggested(all, off);
        found.into_iter().map(|(place, one)| (all[place].id.clone(), one.variable)).collect::<Vec<_>>()
    };
    let level = Kept::Input { device: inputs, channel: 1 };
    assert_eq!(given(&all, &BTreeSet::new()), [(level.clone(), "G.diLevelHigh".to_owned())]);
    assert!(given(&all, &BTreeSet::from([level])).is_empty(), "one that is switched off is left as it is");
    rig.h.cfg(|p| p.stop_trial());
    channel(&mut rig.h, inputs, 1, json!({"safety": "safety"}));
    let all = rig.h.p(|p| listed(p.ledger.document()));
    assert!(given(&all, &BTreeSet::new()).is_empty(), "a safety channel has a program of its own");
}

#[test]
fn two_inputs_with_one_variable_are_not_joined_and_two_outputs_are() {
    let mut rig = Rig::named(0x73);
    let (inputs, outputs) = (rig.inputs, rig.outputs);
    rig.h.cfg(|p| p.stop_trial());
    // `plcchannel` refuses a second one. A merge, or the property set by itself, does not.
    for (slot, variable) in [(inputs, "g.DIPUMPRUNS"), (outputs, "G.doPumpOn")] {
        rig.h.run("setprop", json!({"device": slot.hex(), "key": "plc.ch.1.plc_variable", "value": variable})).unwrap();
    }
    let input = |channel| Kept::Input { device: inputs, channel };
    for names in [None, Some(PlcNames::of(rig.names()))] {
        let all = rows(&rig.channels(), names.as_ref(), &BTreeSet::new());
        assert_eq!((&all[2].stands, &all[3].stands), (&Stands::SameName(vec![input(1)]), &Stands::SameName(vec![input(0)])));
        assert!(matches!(all[1].stands, Stands::NotChecked | Stands::Matched(_)), "{:?}", all[1].stands);
    }
    rig.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    rig.join(|_| {}).unwrap();
    rig.plc.add("G.doPumpOn", on(true));
    rig.turns(4);
    assert!(rig.plc.written().iter().all(|given| given.name != "G.diPumpRuns"));
    let part = rig.pump();
    let Thing::Output(part, _) = part else { panic!("an output") };
    assert_eq!(rig.trial(|t| (t.run().output(part, 0), t.run().output(part, 1))), (Some(true), Some(true)));
}

#[test]
fn a_safety_channel_is_listed_and_not_joined() {
    let mut rig = Rig::named(0x74);
    let inputs = rig.inputs;
    rig.h.cfg(|p| p.stop_trial());
    channel(&mut rig.h, inputs, 0, json!({"safety": "safety"}));
    let row = rig.rows().remove(2);
    assert_eq!((row.stands, row.suggestion), (Stands::Safety, None));
    rig.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    rig.join(|_| {}).unwrap();
    rig.turns(3);
    assert!(rig.plc.written().iter().all(|given| given.name != "G.diPumpRuns"));
}

#[test]
fn a_name_is_suggested_when_it_is_clearly_the_likeliest() {
    let mut rig = Rig::named(0x75);
    rig.plc.add("G.diLevelHigh", on(false));
    rig.plc.add("G.diLevelLow", on(false));
    rig.plc.add("G.doLevelHigh", on(false));
    rig.plc.add("G.aiLevelHigh", Value::Int(0));
    rig.plc.add_constant("G.xLevelHigh", on(true));
    let suggested = |rig: &mut Rig| -> Vec<(usize, String, f64)> {
        let all = rig.rows().into_iter().enumerate();
        all.filter_map(|(place, row)| row.suggestion.map(|s| (place, s.variable, s.score))).collect()
    };
    assert_eq!(suggested(&mut rig), [(3, "G.diLevelHigh".to_owned(), 1.0)]);
    // As likely as another it is none.
    rig.plc.add("H.bLevelHigh", on(false));
    assert_eq!(suggested(&mut rig), []);
    rig.plc.remove("H.bLevelHigh");

    // A variable the PLC does not have asks for another. One that another channel has is not given twice.
    rig.plc.remove("G.doFault");
    rig.plc.add("G.bFaultLamp", on(false));
    assert_eq!(suggested(&mut rig).first().map(|(place, name, _)| (*place, name.as_str())), Some((1, "G.bFaultLamp")));
    let outputs = rig.outputs;
    rig.h.cfg(|p| p.stop_trial());
    channel(&mut rig.h, outputs, 1, json!({"text": "Pump on", "plc_variable": null}));
    assert_eq!(suggested(&mut rig).len(), 1, "G.doPumpOn is that of Q0.0");
    // Two that want the same one get neither.
    channel(&mut rig.h, outputs, 0, json!({"plc_variable": null}));
    assert_eq!(suggested(&mut rig).len(), 1);
    channel(&mut rig.h, outputs, 1, json!({"text": "Pump on 2"}));
    assert_eq!(suggested(&mut rig)[0], (0, "G.doPumpOn".to_owned(), 1.0), "the likelier of the two has it");
}

#[test]
fn values_go_round_between_the_drawing_and_the_program() {
    let mut rig = Rig::joined(0x76);
    let status = rig.trial(|t| t.plc_status().unwrap());
    assert_eq!((status.joined, status.left_out.len(), status.pace), (6, 0, None));
    // At rest: the transmitter gives 4 mA.
    assert_eq!((rig.has("G.diPumpRuns"), rig.has("G.aiPressure"), rig.has("G.rSetpointBack")), (on(false), Value::Int(0), Value::Real(0.0)));

    rig.plc.add("G.doPumpOn", on(true));
    rig.plc.add("G.aoSetpoint", Value::Int(16384));
    let transmitter = rig.transmitter;
    let transmitter = rig.trial(|t| Thing::Part(ecad_simulation::model::Part(t.read().devices_of(transmitter)[0])));
    rig.act(Act::Set { thing: transmitter, to: 5.0 }).unwrap();
    rig.turns(3);
    assert!(rig.is_pump_on() && (rig.setpoint_volts() - 5.0).abs() < 0.001);
    assert_eq!((rig.has("G.diPumpRuns"), rig.has("G.aiPressure"), rig.has("G.rSetpointBack")), (on(true), Value::Int(16384), Value::Real(5.0)));
    let now = rig.trial(|t| t.plc_now());
    assert!(now.iter().all(|now| now.beyond.is_none()) && now.len() == 6);
    let pressure = Kept::Input { device: rig.values_in, channel: 0 };
    assert_eq!(now.iter().find(|now| now.id == pressure).unwrap().value, Value::Int(16384));

    // A broken loop is under the range: 0 mA of 4 to 20.
    rig.act(Act::Fail { thing: transmitter, fault: Fault::Over }).unwrap();
    rig.turns(2);
    assert_eq!(rig.has("G.aiPressure"), Value::Int(i16::MAX), "22 mA stops at the end of INT");
    rig.act(Act::Fail { thing: transmitter, fault: Fault::Under }).unwrap();
    rig.turns(2);
    assert_eq!(rig.has("G.aiPressure"), Value::Int(-1024), "3.5 mA");
}

#[test]
fn a_forced_input_is_written_as_it_is_forced() {
    let mut rig = Rig::joined(0x77);
    let (inputs, values_in) = (rig.inputs, rig.values_in);
    let Thing::Input(device, channel) = rig.thing(Kept::Input { device: inputs, channel: 0 }) else { panic!("an input") };
    rig.act(Act::Force { device, channel, value: Some(true) }).unwrap();
    let Thing::Input(device, channel) = rig.thing(Kept::Input { device: values_in, channel: 0 }) else { panic!("an input") };
    rig.act(Act::ForceValue { device, channel, to: 20.0 }).unwrap();
    rig.turns(2);
    assert_eq!((rig.has("G.diPumpRuns"), rig.has("G.aiPressure")), (on(true), Value::Int(32767)));
    assert!(!rig.is_pump_on());
    // All of them are let go at once, digital and analogue.
    assert!(rig.trial(|t| t.is_forcing()));
    rig.trial(|t| t.release_all()).unwrap();
    assert!(!rig.trial(|t| t.is_forcing()));
    rig.turns(2);
    assert_eq!((rig.has("G.diPumpRuns"), rig.has("G.aiPressure")), (on(false), Value::Int(0)));
}

#[test]
fn a_scale_of_ones_own_goes_both_ways_and_a_value_beyond_the_range_is_told() {
    let mut rig = Rig::named(0x78);
    let setpoint = Kept::Output { device: rig.values_out, channel: 0 };
    let pressure = Kept::Input { device: rig.values_in, channel: 0 };
    rig.plc.add("G.aoSetpoint", Value::Real(50.0));
    let scales =
        [(setpoint.clone(), Scale::new([0.0, 100.0], [0.0, 10.0]).unwrap()), (pressure, Scale::new([5530.0, 27648.0], [4.0, 20.0]).unwrap())];
    rig.join(|join| join.own.scales.extend(scales)).unwrap();
    rig.turns(3);
    assert_eq!((rig.setpoint_volts(), rig.has("G.aiPressure")), (5.0, Value::Int(5530)));
    let beyond = |rig: &mut Rig| rig.trial(|t| t.plc_now()).into_iter().find(|now| now.id == setpoint).unwrap().beyond;
    assert_eq!(beyond(&mut rig), None);
    for (gives, volts, side) in [(130.0, 10.0, Some(Side::Over)), (-1.0, 0.0, Some(Side::Under)), (100.0, 10.0, None)] {
        rig.plc.add("G.aoSetpoint", Value::Real(gives));
        rig.turns(2);
        assert_eq!((rig.setpoint_volts(), beyond(&mut rig)), (volts, side), "{gives}");
    }
    // What is no number changes nothing.
    rig.plc.add("G.aoSetpoint", Value::Real(f32::NAN));
    rig.turns(2);
    assert_eq!(rig.setpoint_volts(), 10.0);
}

#[test]
fn a_scale_is_kept_as_two_pairs_and_one_with_no_length_is_refused() {
    let scale = Scale::new([0.0, 27648.0], [20.0, 4.0]).unwrap();
    let text = serde_json::to_string(&scale).unwrap();
    assert_eq!(text, r#"{"raw":[0.0,27648.0],"range":[20.0,4.0]}"#);
    assert_eq!(serde_json::from_str::<Scale>(&text).unwrap(), scale);
    assert!(serde_json::from_str::<Scale>(r#"{"raw":[1,1],"range":[4,20]}"#).is_err());
    assert_eq!(Scale::new([0.0, f64::INFINITY], [4.0, 20.0]), Err(NoScale));
}

#[test]
fn a_person_can_not_work_an_output_of_the_plc_and_can_work_the_others() {
    let mut rig = Rig::named(0x79);
    rig.plc.remove("G.doFault");
    rig.join(|_| {}).unwrap();
    rig.turns(2);
    let (pump, setpoint) = (rig.pump(), rig.setpoint());
    let Thing::Output(device, _) = pump else { panic!("an output") };
    assert_eq!(rig.act(Act::Output { device, channel: 0, on: true }), Err(NotDone::PlcWorks));
    assert_eq!(rig.act(Act::Set { thing: setpoint, to: 3.0 }), Err(NotDone::PlcWorks));
    assert_eq!(rig.act(Act::Output { device, channel: 1, on: true }), Ok(()), "the PLC has no variable for it");
    rig.turns(2);
    assert_eq!(rig.trial(|t| t.run().output(device, 1)), Some(true));
    assert_eq!(rig.trial(|t| [0, 1].map(|channel| t.is_worked_by_plc(Thing::Output(device, channel)))), [true, false]);

    // A fault made in an output stays, whatever the program sets, and then it is as the program has it.
    rig.act(Act::Fail { thing: setpoint, fault: Fault::Over }).unwrap();
    rig.plc.add("G.aoSetpoint", Value::Int(32767));
    rig.turns(2);
    assert_eq!(rig.has("G.rSetpointBack"), Value::Real(11.0));
    rig.act(Act::Mend(setpoint)).unwrap();
    rig.turns(2);
    assert_eq!((rig.setpoint_volts(), rig.has("G.rSetpointBack")), (10.0, Value::Real(10.0)));
}

/// Joined, with the pump on and the setpoint at 10 V, and both seen by the PLC.
fn running(seed: u64) -> Rig {
    let mut rig = Rig::joined(seed);
    works(&mut rig);
    rig
}

fn works(rig: &mut Rig) {
    rig.plc.add("G.doPumpOn", on(true));
    rig.plc.add("G.aoSetpoint", Value::Int(32767));
    rig.turns(3);
    assert!(rig.is_pump_on() && rig.has("G.diPumpRuns") == on(true) && rig.setpoint_volts() == 10.0);
}

#[test]
fn when_the_plc_stops_its_outputs_go_off_and_the_circuit_goes_on() {
    let mut rig = running(0x7a);
    for state in [PlcState::Stopped, PlcState::Config, PlcState::NoProgram] {
        rig.plc.set_state(state);
        rig.turns(2);
        assert_eq!(rig.state(), LinkState::Stopped(state));
        assert!(!rig.is_pump_on() && rig.setpoint_volts() == 0.0);
        assert!(rig.frame());
        assert_eq!(rig.has("G.diPumpRuns"), on(true), "nothing is written to a PLC that has stopped");
        let Thing::Output(device, channel) = rig.pump() else { panic!("an output") };
        assert_eq!(rig.act(Act::Output { device, channel, on: true }), Err(NotDone::PlcWorks));
        rig.plc.set_state(PlcState::Running);
        rig.turns(3);
        assert_eq!(rig.state(), LinkState::Working);
        assert!(rig.is_pump_on() && rig.setpoint_volts() == 10.0);
    }
}

#[test]
fn when_the_link_is_lost_everything_stays_and_it_comes_back_by_itself() {
    let mut rig = running(0x7b);
    rig.plc.go_away_after(0);
    rig.turns(3);
    let LinkState::Lost { trouble: Trouble::GoneAway, since } = rig.state() else { panic!("{:?}", rig.state()) };
    assert!(since >= Duration::from_millis(200), "{since:?}");
    assert!(rig.is_pump_on() && rig.setpoint_volts() == 10.0 && rig.frame());
    assert_eq!(rig.has("G.diPumpRuns"), on(true));
    rig.plc.add("G.doPumpOn", on(false));
    rig.plc.come_back();
    rig.turns(3);
    assert_eq!((rig.state(), rig.is_pump_on(), rig.has("G.diPumpRuns")), (LinkState::Working, false, on(false)));
}

#[test]
fn a_program_with_other_types_goes_on_after_the_restart() {
    let mut rig = running(0x7c);
    rig.plc.add("G.aoSetpoint", Value::Real(2.5));
    rig.plc.add("G.rSetpointBack", Value::Uint(0));
    rig.plc.restart();
    rig.turns(4);
    assert_eq!((rig.state(), rig.setpoint_volts(), rig.has("G.rSetpointBack")), (LinkState::Working, 2.5, Value::Uint(8192)));
}

#[test]
fn while_the_trial_is_paused_nothing_goes_over_and_a_step_exchanges_once() {
    let mut rig = running(0x7d);
    rig.trial(|t| t.is_running = false);
    rig.plc.add("G.doPumpOn", on(false));
    let device = rig.inputs;
    let Thing::Input(part, channel) = rig.thing(Kept::Input { device, channel: 0 }) else { panic!("an input") };
    rig.act(Act::Force { device: part, channel, value: Some(false) }).unwrap();
    rig.turns(3);
    assert!(rig.is_pump_on());
    assert_eq!(rig.has("G.diPumpRuns"), on(true));
    rig.trial(Trial::step);
    assert!(!rig.is_pump_on());
    rig.turns(1);
    assert_eq!(rig.has("G.diPumpRuns"), on(false));
}

#[test]
fn a_reset_and_a_test_leave_the_link_working() {
    let mut rig = running(0x7e);
    rig.trial(Trial::reset);
    assert!(!rig.is_pump_on());
    rig.turns(1);
    assert!(rig.is_pump_on(), "the PLC has it on");

    let script = Script::from_json(r#"{ "format": "ecad-test/1", "test": "waits", "steps": [ { "wait_ms": 200 } ] }"#).unwrap();
    rig.trial(|t| t.begin_test(&script)).unwrap();
    rig.turns(1);
    assert!(rig.trial(|t| t.is_testing()) && !rig.is_pump_on(), "the circuit is the test's");
    assert_eq!(rig.has("G.diPumpRuns"), on(true), "and the PLC keeps what it had");
    rig.turns(3);
    assert!(!rig.trial(|t| t.is_testing()) && rig.is_pump_on());
    assert!(rig.trial(|t| t.outcome().is_some()), "what came of the test can be read still");
}

#[test]
fn leaving_keeps_the_last_values_and_disconnecting_puts_both_sides_back() {
    let mut rig = running(0x7f);
    rig.trial(Trial::leave_plc);
    let Thing::Output(device, channel) = rig.pump() else { panic!("an output") };
    let settled = || std::thread::sleep(Duration::from_millis(20));
    let _ = rig.time.let_go();
    rig.plc.add("G.doPumpOn", on(false));
    rig.frame();
    settled();
    assert!(rig.is_pump_on() && rig.setpoint_volts() == 10.0 && rig.trial(|t| t.plc_status()).is_none());
    // It is the person's, and the program hears nothing of it.
    rig.act(Act::Output { device, channel, on: false }).unwrap();
    rig.frame();
    settled();
    assert_eq!((rig.has("G.diPumpRuns"), rig.has("G.rSetpointBack")), (on(true), Value::Real(10.0)));
    rig.act(Act::Output { device, channel, on: true }).unwrap();

    rig.h.cfg(|p| p.disconnect_plc());
    assert_eq!(rig.end(), Some(End::PutBack));
    assert_eq!((rig.has("G.diPumpRuns"), rig.has("G.rSetpointBack")), (on(false), Value::Real(0.0)));
    assert_eq!(rig.has("G.aoSetpoint"), Value::Int(32767), "its outputs are the program's");
    assert_eq!((rig.is_pump_on(), rig.setpoint_volts()), (true, 0.0), "a person switched the pump since");
}

#[test]
fn joining_again_goes_on_with_the_connection_and_what_the_circuit_has_now() {
    let mut rig = running(0x85);
    for is_other_trial in [false, true] {
        if is_other_trial {
            rig.h.cfg(|p| p.stop_trial());
            rig.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
        } else {
            rig.trial(Trial::leave_plc);
        }
        let _ = rig.time.let_go();
        rig.plc.add("G.doPumpOn", on(is_other_trial));
        assert_eq!(rig.has("G.diPumpRuns"), on(!is_other_trial), "as it was");
        // The PLC keeps the first round waiting, which could be over before it is looked at.
        rig.plc.hold();
        rig.join(|_| {}).unwrap();
        assert_eq!(rig.state(), LinkState::Connecting { trouble: None });
        rig.plc.release();
        rig.turns(3);
        assert_eq!((rig.state(), rig.is_pump_on(), rig.has("G.diPumpRuns")), (LinkState::Working, is_other_trial, on(is_other_trial)));
    }
    assert_eq!(rig.plc.connected_to().len(), 1);
}

#[test]
fn a_name_changes_only_while_nothing_goes_over_and_a_channel_is_switched_at_any_time() {
    let mut rig = running(0x86);
    let (inputs, outputs, values_in) = (rig.inputs, rig.outputs, rig.values_in);
    let follow = |rig: &mut Rig, own: &Own| {
        let channels = rig.h.p(|p| p.trial().unwrap().plc_channels(p));
        rig.h.cfg(|p| p.follow_plc(&channels, own));
    };
    let name = |variable: &str| json!({"slot": inputs.hex(), "channel": 0, "plc_variable": variable});
    let other = json!({"slot": inputs.hex(), "channel": 0, "plc_variable": "G.x", "text": "Other"});
    let is_refused = |rig: &mut Rig, command: &str, params: &serde_json::Value, why: &str| {
        let refused = rig.h.run(command, params.clone()).unwrap_err().to_string();
        assert!(refused.contains(why), "{command} {params}: {refused}");
    };
    let (is_live, is_tried) = ("Turn PLC live off to change names", "can't be changed while the simulation runs");
    is_refused(&mut rig, "plcchannel", &name("G.diOther"), is_live);
    is_refused(&mut rig, "plcchannel", &other, is_tried);

    // The trial goes on, and with nothing going over the variable is the one thing of the drawing that can be changed.
    rig.trial(Trial::leave_plc);
    rig.h.run("plcchannel", name("G.diOther")).unwrap();
    is_refused(&mut rig, "plcchannel", &other, is_tried);
    rig.join(|_| {}).unwrap();
    is_refused(&mut rig, "u", &json!({}), is_live);
    rig.trial(Trial::leave_plc);
    // Undoing it is such a change too.
    rig.h.run("u", json!({})).unwrap();
    rig.join(|_| {}).unwrap();
    works(&mut rig);

    // Switched off: 0 on the side it goes to, once, and then left alone.
    let mut own = Own::default();
    own.off.extend([Kept::Output { device: outputs, channel: 0 }, Kept::Input { device: values_in, channel: 1 }]);
    follow(&mut rig, &own);
    assert!(!rig.is_pump_on() && rig.setpoint_volts() == 10.0);
    rig.turns(3);
    assert_eq!((rig.has("G.rSetpointBack"), rig.is_pump_on()), (Value::Real(0.0), false));
    rig.plc.add("G.rSetpointBack", Value::Real(3.0));
    let Thing::Output(device, channel) = rig.pump() else { panic!("an output") };
    rig.act(Act::Output { device, channel, on: true }).unwrap();
    rig.turns(3);
    assert_eq!((rig.has("G.rSetpointBack"), rig.is_pump_on()), (Value::Real(3.0), true));
    let status = rig.trial(|t| t.plc_status().unwrap());
    assert_eq!((status.joined, status.not_joined.len()), (4, 1));

    // Also while nothing goes over.
    rig.trial(Trial::leave_plc);
    let _ = rig.time.let_go();
    own.off.insert(Kept::Input { device: inputs, channel: 0 });
    follow(&mut rig, &own);
    for _ in 0..2000 {
        if rig.has("G.diPumpRuns") == on(false) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("it is 0 at once");
}

#[test]
fn the_end_of_a_trial_leaves_the_plc_as_it_is_and_the_end_of_the_project_puts_it_back() {
    let mut rig = running(0x80);
    let ending = rig.h.p(|p| p.plc_ending().cloned()).unwrap();
    rig.h.cfg(|p| p.stop_trial());
    assert!(ending.how().is_none() && rig.h.p(|p| p.is_plc_held()));
    assert_eq!(rig.has("G.diPumpRuns"), on(true));
    rig.h.close_all();
    assert_eq!(ending.wait(Duration::from_secs(20)), Some(End::PutBack));
    assert_eq!(rig.has("G.diPumpRuns"), on(false));
}

#[test]
fn a_plc_that_is_gone_at_the_end_is_told_and_holds_nothing_up() {
    let mut rig = running(0x81);
    rig.plc.hold();
    assert!(rig.time.let_go() && rig.plc.is_holding());
    // The call to the PLC does not come back here until it is released.
    rig.h.cfg(|p| p.disconnect_plc());
    assert_eq!(rig.h.p(|p| p.plc_ending().unwrap().how()), None);
    rig.plc.go_away_after(0);
    rig.plc.release();
    assert_eq!(rig.end(), Some(End::NotPutBack(Trouble::GoneAway)));
}

#[test]
fn another_link_begins_after_the_last_round_of_the_one_before() {
    let mut rig = running(0x82);
    rig.time = FakeTime::new();
    rig.h.cfg(|p| p.disconnect_plc());
    rig.join(|_| {}).unwrap();
    assert!(!rig.is_pump_on(), "until the new link has heard it");
    rig.turns(3);
    assert!(rig.is_pump_on());
    assert_eq!(rig.has("G.diPumpRuns"), on(true));
    let written: Vec<Value> = rig.plc.written().into_iter().filter(|given| given.name == "G.diPumpRuns").map(|given| given.value).collect();
    assert_eq!(written.last(), Some(&on(true)), "{written:?}");
    rig.h.cfg(|p| p.stop_trial());
    assert_eq!(rig.join(|_| {}), Err(NotJoined::NoTrial));
}

#[test]
fn a_plc_that_is_not_there_is_told_while_the_link_goes_on_trying() {
    let mut rig = Rig::named(0x83);
    rig.plc.fail_connecting(Some(Trouble::NotStarted));
    rig.join(|_| {}).unwrap();
    rig.turns(1);
    assert_eq!(rig.state(), LinkState::Connecting { trouble: Some(Trouble::NotStarted) });
    let Thing::Output(device, channel) = rig.pump() else { panic!("an output") };
    assert_eq!(rig.act(Act::Output { device, channel, on: true }), Ok(()), "no PLC works it yet");
    rig.plc.fail_connecting(None);
    rig.turns(2);
    assert_eq!((rig.state(), rig.is_pump_on()), (LinkState::Working, false));
    assert_eq!(rig.trial(|t| t.plc_names()).unwrap().len(), 6);
}

#[test]
fn a_trial_that_matches_the_plc_goes_as_fast_and_stands_with_it() {
    let mut rig = Rig::named(0x84);
    rig.plc.tell_cycles(CycleNames { count: "S.count".to_owned(), length: "S.length".to_owned(), unit: Duration::from_nanos(100) });
    rig.plc.add("S.length", Value::Udint(100_000));
    rig.plc.add("S.count", Value::Udint(0));
    rig.join(|_| {}).unwrap();
    rig.trial(|t| t.set_speed(2.0));
    let mut count = 0;
    let mut cycles = |rig: &mut Rig, turns: usize, each: u32| {
        for _ in 0..turns {
            count += each;
            rig.plc.add("S.count", Value::Udint(count));
            rig.turns(1);
        }
    };
    let passes = |rig: &mut Rig| {
        let before = rig.trial(|t| t.run().now_ms());
        rig.frame();
        rig.trial(|t| t.run().now_ms()) - before
    };
    cycles(&mut rig, 25, 5);
    assert_eq!((rig.trial(|t| t.goes_at()), passes(&mut rig)), (2.0, 200), "it is off at the start");
    rig.trial(|t| t.match_plc_speed(true));
    assert!((rig.trial(|t| t.goes_at()) - 0.5).abs() < 0.001 && (49..=51).contains(&passes(&mut rig)));
    cycles(&mut rig, 30, 5);
    let status = rig.trial(|t| t.plc_status().unwrap());
    assert!(status.is_matching_speed && status.pace.unwrap().is_slow);

    // It stands, as at a breakpoint. What goes over the link does so still.
    cycles(&mut rig, 21, 0);
    rig.plc.add("G.doPumpOn", on(true));
    rig.turns(1);
    assert_eq!((rig.trial(|t| t.goes_at()), passes(&mut rig)), (0.0, 0));
    assert!(rig.is_pump_on() && rig.trial(|t| t.is_running));
    cycles(&mut rig, 21, 10);
    assert!((rig.trial(|t| t.goes_at()) - 1.0).abs() < 0.001);
    // One that has stopped has no speed, and the circuit goes on at its own.
    rig.plc.set_state(PlcState::Stopped);
    rig.turns(2);
    assert_eq!(rig.trial(|t| (t.goes_at(), t.speed())), (2.0, 2.0));
    rig.plc.set_state(PlcState::Running);
    cycles(&mut rig, 25, 5);
    rig.trial(|t| t.match_plc_speed(false));
    assert_eq!(rig.trial(|t| t.goes_at()), 2.0);
}

#[test]
fn a_channel_is_offered_the_free_variables_that_fit_it_first() {
    let mut rig = Rig::named(0x91);
    for name in [
        "G.diLevelHigh",
        "G.doSpare",
        "MAIN.bLevel",
        "MAIN.bStep",
        "Global_Version.bNew",
        "TwinCAT_SystemInfoVarList.bBusy",
        "Configuration.GdsPull.bBusy",
    ] {
        rig.plc.add(name, on(false));
    }
    rig.plc.add_constant("G.cHigh", on(true));
    let (names, all) = (PlcNames::of(rig.names()), rig.channels());
    let level = all.iter().find(|c| c.address.as_deref() == Some("I0.1")).unwrap();
    let offers = names.offers(level, &all);
    let named = |is: fn(&Offer) -> bool| offers.iter().filter(|(of, _)| is(of)).map(|(_, name)| name.as_str()).collect::<Vec<_>>();
    assert_eq!(named(|of| *of == Offer::Fitting), ["G.diLevelHigh", "MAIN.bLevel"]);
    assert_eq!(named(|of| *of == Offer::Other), ["MAIN.bStep", "G.doSpare"], "what goes the other way is last");
    let holder = Kept::Input { device: rig.inputs, channel: 0 };
    assert!(offers.contains(&(Offer::Taken(holder), "G.diPumpRuns".into())), "{offers:?}");
    assert!(
        offers.iter().all(|(_, name)| !["Global_", "TwinCAT_", "Configuration.", "G.c", "G.ai"].iter().any(|begins| name.starts_with(begins))),
        "{offers:?}"
    );
    // The one it has itself is free for it.
    let pump = all.iter().find(|c| c.address.as_deref() == Some("I0.0")).unwrap();
    assert_eq!(names.offers(pump, &all)[0], (Offer::Fitting, "G.diPumpRuns".into()));
}
