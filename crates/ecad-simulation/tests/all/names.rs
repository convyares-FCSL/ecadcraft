//! The names of things, there and back.

use std::collections::BTreeSet;

use ecad_electrical::symbols::StarterKey as K;
use ecad_electrical::wires::words;
use ecad_model::connectivity::wiring::NumberBy;
use ecad_model::objects::plc::{AddressStyle, DigitalSignal, PlcSlot, Signal};
use ecad_model::objects::wire::{NumberKind, WireNumber};
use ecad_model::{DeviceType, Document};
use ecad_simulation::model::{Kind, Moves, Names, Part, Thing};
use ecad_simulation::names::Named;
use ecad_simulation::read::{Read, read};

use super::reader::plc::card;
use super::reader::{Board, motor};

/// Every thing of `read` that has a name.
fn things(read: &Read) -> Vec<Thing> {
    let mut out = Vec::new();
    for (i, d) in read.circuit.devices.iter().enumerate() {
        out.push(Thing::Part(Part(i)));
        out.extend(d.ways.iter().filter_map(|w| if let Moves::Channel(n) = w.moves { Some(Thing::Output(Part(i), n)) } else { None }));
        if let Some(Kind::Card(c)) = &d.kind {
            out.extend(c.inputs.iter().map(|x| Thing::Input(Part(i), x.channel)));
        }
    }
    out.extend(read.circuit.wires.iter().map(|w| Thing::Wire(w.id)));
    out.extend((0..read.circuit.mains.len()).map(Thing::Mains));
    out
}

/// The names of `doc`, each held to lead back to its thing and to be of no other.
fn named(doc: &Document) -> (Read, Named) {
    let read = read(doc);
    let names = Named::of(doc, &read);
    let all = things(&read);
    let mut seen = BTreeSet::new();
    for thing in &all {
        let name = names.name(*thing);
        assert_eq!(names.find(&name), Some(*thing), "{name}");
        assert_eq!(names.find(&format!(" {} ", name.to_uppercase())), Some(*thing), "{name}");
        assert!(seen.insert(name.to_lowercase()), "{name} twice");
        let id = names.id(*thing).unwrap_or_else(|| panic!("{name} has no id"));
        assert_eq!(names.with_id(&id), Some(*thing), "{name}");
    }
    (read, names)
}

/// Every wire of `doc`, once numbered by its net and once by itself, is found by its ends with the number that is asked for it alone.
pub(super) fn are_numbered(doc: &Document, read: &Read) {
    for by in [NumberBy::Net, NumberBy::Conductor] {
        let mut doc = doc.clone();
        doc.edit_parts(|p| {
            p.settings.wiring.number_by = by;
            // One in five has none, and of the others a few have the same.
            for (i, w) in p.wires.values_mut().enumerate().filter(|(i, _)| i % 5 != 4) {
                w.number = Some(WireNumber { text: format!("{}", 900 + i / 2).parse().unwrap(), kind: NumberKind::Fixed });
            }
        });
        let names = Named::of(&doc, read);
        let numbered = |w| words::number_known(&doc, w).map(|n| format!("{} ({n})", words::wire_ends(&doc, w)));
        let all: Vec<_> = read.circuit.wires.iter().map(|w| (w.id, numbered(w.id))).collect();
        for (w, name) in all.iter().filter_map(|(w, name)| Some((w, name.as_ref()?))) {
            let is_only = all.iter().filter(|(_, other)| other.as_ref() == Some(name)).count() == 1;
            assert_eq!(names.find(name), is_only.then_some(Thing::Wire(*w)), "{by:?}: {name}");
        }
    }
}

#[test]
fn every_thing_of_the_motor_circuit_has_its_name_there_and_back() {
    let m = motor();
    let (read, names) = named(&m.doc);
    let part = |c| Thing::Part(Part(read.devices_of(c)[0]));
    for c in [m.breaker, m.contactor, m.overload, m.motor, m.emergency_stop, m.stop, m.start, m.control, m.lamp] {
        let tag = ecad_electrical::devices::tags::tag_shown_of(&m.doc, c).unwrap();
        assert_eq!((names.name(part(c)), names.find(&tag)), (tag.clone(), Some(part(c))));
    }
    assert_eq!(names.find("L1"), Some(Thing::Mains(0)));
    let tag = |c| names.name(part(c));
    let (a, b) = (format!("{}:2", tag(m.breaker)), format!("{}:1", tag(m.contactor)));
    let there = names.find(&format!("{a} to {b}"));
    assert!(matches!(there, Some(Thing::Wire(_))), "{a} to {b}");
    assert_eq!(names.find(&format!("{b} to {a}")), there, "either way round");
    assert_eq!(names.find("-Q99"), None);
}

#[test]
fn a_wire_is_found_by_its_number_when_no_other_has_it() {
    let mut m = motor();
    let [one, two, three] = m.doc.wires().keys().copied().take(3).collect::<Vec<_>>().try_into().unwrap();
    m.doc.edit_parts(|p| {
        p.settings.wiring.number_by = NumberBy::Conductor;
        for (w, n) in [(one, "801"), (two, "802"), (three, "802")] {
            p.wires.get_mut(&w).unwrap().number = Some(WireNumber { text: n.parse().unwrap(), kind: NumberKind::Fixed });
        }
    });
    let (_, names) = named(&m.doc);
    assert_eq!((names.find("801"), names.find("802")), (Some(Thing::Wire(one)), None));
}

#[test]
fn parts_and_channels_are_named_by_what_they_are_on() {
    let mut b = Board::new();
    let x = b.terminal(1, K::TerminalBlock, None, "1");
    b.terminal(1, K::TerminalBlockDisconnect, Some(x), "4");
    let bank = b.place(1, K::Fusebank4);
    let on = |signal, style| PlcSlot { address_style: Some(style), ..card(&[(signal, 2)]) };
    let rows = "1;signal;0\n2;signal;1\nM;common;0-1\nL+;supply in;0-1;A";
    let q = b.slot("-A1", on(Signal::DigitalOut(DigitalSignal::Dc24v), AddressStyle::Percent), rows);
    let i = b.slot("-A2", on(Signal::DigitalIn(DigitalSignal::Dc24v), AddressStyle::Percent), rows);
    b.set(q, |t| {
        let DeviceType::PlcSlot(m) = t else { panic!("a slot") };
        assert!(m.edit_channel(0, |c| c.address = Some("Q0.0".parse().unwrap())));
    });
    for c in [q, i] {
        b.channels(1, c);
    }
    let (read, names) = named(&b.finish());
    let named = |c, part: &str| {
        let at = read.devices_of(c).iter().find(|i| read.part_of(**i) == Some(part)).unwrap();
        names.name(Thing::Part(Part(*at)))
    };
    let of = |c| names.name(Thing::Part(Part(read.devices_of(c)[0])));
    assert_eq!(named(x, "4"), format!("{}:4", of(x)));
    assert!(named(bank, "3").ends_with(":3"));
    let (card, inputs) = (Part(read.devices_of(q)[0]), Part(read.devices_of(i)[0]));
    assert_eq!(names.name(Thing::Output(card, 0)), "Q0.0", "as it is typed");
    for name in ["%Q0.0", "-A1:DQ0"] {
        assert_eq!(names.find(name), Some(Thing::Output(card, 0)), "{name}");
    }
    assert_eq!(names.name(Thing::Input(inputs, 1)), "-A2:DI1", "a card on no node has no address");
}

#[test]
fn things_with_one_name_are_told_apart() {
    let mut b = Board::new();
    let lamps = [K::Lamp; 3].map(|k| b.place(1, k));
    b.edit(move |p| {
        for c in lamps {
            let d = p.devices.get_mut(&c).unwrap();
            *d = d.with_tag(Some("-P7"), ecad_model::naming::tag::TagState::Fixed);
        }
    });
    let (read, names) = named(&b.finish());
    assert_eq!(names.find("-P7"), None, "it is the name of three");
    for c in lamps {
        let name = names.name(Thing::Part(Part(read.devices_of(c)[0])));
        assert!(name.starts_with("-P7 "), "{name}");
    }
}
