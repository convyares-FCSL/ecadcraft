//! The built-in symbols of what controls a machine, drawn and tried: a safety relay with an emergency stop and its reset, a power supply
//! with its healthy contact, a drive drawn in two, a selector of three positions, and earth.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::DeviceId;
use ecad_model::objects::plc::{DigitalSignal, Signal};
use ecad_simulation::model::{Kind, Moves};
use ecad_simulation::run::{Act, State};

use super::grey::Tried;
use super::reader::{Board, plc::card};

struct Safe {
    b: Board,
    relay: DeviceId,
    stop: DeviceId,
    lamp: DeviceId,
}

/// A safety relay on 24 V with a two-pole emergency stop, its first contact lighting a lamp. Its reset is not wired yet.
fn safe() -> Safe {
    let mut b = Board::new();
    b.dc_24v();
    let [relay, stop, lamp] = [K::Safetyrelay, K::Estop2, K::Lamp].map(|key| b.place(1, key));
    b.arrow_to(1, "24V", (relay, "A1"));
    b.arrow_to(1, "0V", (relay, "A2"));
    for [a, z] in [[(relay, "S11"), (stop, "11")], [(relay, "S21"), (stop, "21")], [(stop, "12"), (relay, "S12")], [(stop, "22"), (relay, "S22")]] {
        b.wire(1, &[a, z]);
    }
    b.arrow_to(1, "24V", (relay, "13"));
    b.wire(1, &[(relay, "14"), (lamp, "X1")]);
    b.arrow_to(1, "0V", (lamp, "X2"));
    Safe { b, relay, stop, lamp }
}

#[test]
fn a_safety_relay_is_reset_through_a_button_from_24_v() {
    let mut s = safe();
    let reset = s.b.place(1, K::Pbno);
    s.b.arrow_to(1, "24V", (reset, "13"));
    s.b.wire(1, &[(reset, "14"), (s.relay, "S34")]);
    let mut t = Tried::of(&s.b.finish(), "{}");
    assert_eq!((t.state(s.relay), t.state(s.lamp)), (State::WaitsForReset, State::Off));
    assert!(!t.is_live((s.relay, "Y32")), "its signal out is off with it");
    t.act(Act::Press, reset);
    assert_eq!(t.state(s.relay), State::WaitsForReset, "it comes when the button is let go");
    t.act(Act::LetGo, reset);
    assert_eq!((t.state(s.relay), t.state(s.lamp)), (State::On, State::Lit));
    assert!(t.is_live((s.relay, "Y32")));
    t.push(s.stop);
    assert_eq!((t.state(s.relay), t.state(s.lamp)), (State::Off, State::Off));
    t.push(s.stop);
    assert_eq!(t.state(s.relay), State::WaitsForReset, "the emergency stop stays in, and let go it starts nothing");
    t.push(reset);
    assert_eq!(t.state(s.relay), State::On);
}

#[test]
fn a_safety_relay_is_reset_by_an_output_of_a_plc() {
    let mut s = safe();
    let q = s.b.slot("-A2", card(&[(Signal::DigitalOut(DigitalSignal::Dc24v), 1)]), "1;signal;0\nM;common;0\nL+;supply in;0;A");
    s.b.channels(1, q);
    s.b.arrow_to(1, "24V", (q, "L+"));
    s.b.arrow_to(1, "0V", (q, "M"));
    s.b.wire(1, &[(q, "1"), (s.relay, "S34")]);
    let mut t = Tried::of(&s.b.finish(), "{}");
    assert_eq!(t.state(s.relay), State::WaitsForReset);
    for (on, then) in [(true, State::WaitsForReset), (false, State::On)] {
        t.act(|device| Act::Output { device, channel: 0, on }, q);
        assert_eq!(t.state(s.relay), then, "output {on}");
    }
}

/// One contact alone that opens: the relay waits for the other one too.
#[test]
fn both_channels_of_the_safety_relay_are_watched() {
    let mut b = Board::new();
    b.dc_24v();
    let relay = b.place(1, K::Safetyrelay);
    let [one, two] = [K::Estop1; 2].map(|key| b.place(1, key));
    b.arrow_to(1, "24V", (relay, "A1"));
    b.arrow_to(1, "0V", (relay, "A2"));
    for (stop, out, back) in [(one, "S11", "S12"), (two, "S21", "S22")] {
        b.wire(1, &[(relay, out), (stop, "11")]);
        b.wire(1, &[(stop, "12"), (relay, back)]);
    }
    let mut t = Tried::of(&b.finish(), "{}");
    assert_eq!(t.state(relay), State::WaitsForReset);
    t.push(one);
    assert_eq!(t.state(relay), State::WaitsForChannel);
    t.push(one);
    assert_eq!(t.state(relay), State::WaitsForChannel, "until both have been open");
}

/// The relay drawn without its contacts moves the ones that are placed with its tag.
#[test]
fn contacts_placed_apart_are_the_safety_relays() {
    let mut b = Board::new();
    b.dc_24v();
    let relay = b.place(1, K::Safetyhead);
    b.add(2, K::No, relay);
    b.add(2, K::Nc, relay);
    let t = Tried::of(&b.finish(), "{}");
    assert!(matches!(t.kind(relay), Some(Kind::SafetyRelay(_))), "{:?}", t.kind(relay));
    let ways = &t.read.circuit.devices[t.part(relay).0].ways;
    let closed: Vec<bool> = ways.iter().map(|w| w.closed_at_rest).collect();
    assert_eq!(closed, [false, false, true], "its signal out, the NO and the NC");
    assert!(ways.iter().all(|w| w.moves == Moves::WithDevice));
}

#[test]
fn the_healthy_contact_of_a_power_supply_follows_it() {
    let mut b = Board::new();
    b.incoming();
    let [supply, feed, lamp] = [K::Psuok1, K::Mcb1, K::Lamp].map(|key| b.place(1, key));
    b.arrow_to(1, "L1", (feed, "1"));
    b.wire(1, &[(feed, "2"), (supply, "L")]);
    b.arrow_to(1, "N", (supply, "N"));
    b.set(supply, |t| {
        let ecad_model::DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Psu(p)) = t else { panic!("a power supply") };
        p.output = super::reader::volts(24.0, ecad_model::geometry::units::Current::Dc);
    });
    // The second plus feeds the contact, and the second minus is the way back: each pair is one inside.
    b.wire(1, &[(supply, "+2"), (supply, "13")]);
    b.wire(1, &[(supply, "14"), (lamp, "X1")]);
    b.wire(1, &[(lamp, "X2"), (supply, "-2")]);
    let mut t = Tried::of(&b.finish(), "{}");
    assert_eq!((t.state(supply), t.state(lamp)), (State::On, State::Lit));
    t.act(|device| Act::Switch { device, on: false }, feed);
    assert_eq!((t.state(supply), t.state(lamp)), (State::Off, State::Off));
}

/// The power of a drive on one page and its control terminals on another are one drive.
#[test]
fn a_drive_drawn_in_two_is_one() {
    for (key, phases) in [(K::Drive3, 3), (K::Drive1, 2)] {
        let mut b = Board::new();
        b.dc_24v();
        let drive = b.place(1, key);
        let alone = b.place(1, key);
        b.add(2, K::Drivectl, drive);
        let t = Tried::of(&b.finish(), "{}");
        let of = |c| if let Some(Kind::Drive(d)) = t.kind(c) { d } else { panic!("{key:?}: {:?}", t.kind(c)) };
        let (whole, power) = (of(drive), of(alone));
        assert_eq!((whole.input.len(), whole.enable.is_some(), whole.direction.is_some(), whole.safe_stop.len()), (phases, true, true, 2), "{key:?}");
        assert_eq!((power.input.len(), power.enable, power.safe_stop.len()), (phases, None, 0), "{key:?} runs as soon as it is fed");
        assert_eq!(t.read.circuit.devices[t.part(drive).0].ways.len(), 1, "its ready contact");
    }
}

#[test]
fn a_selector_of_three_positions_closes_one_contact_on_each_side() {
    let mut b = Board::new();
    b.dc_24v();
    let selector = b.place(1, K::Sel3);
    b.arrow_to(1, "24V", (selector, "13"));
    b.arrow_to(1, "24V", (selector, "23"));
    let lamps = ["14", "24"].map(|out| {
        let lamp = b.place(1, K::Lamp);
        b.wire(1, &[(selector, out), (lamp, "X1")]);
        b.arrow_to(1, "0V", (lamp, "X2"));
        lamp
    });
    let mut t = Tried::of(&b.finish(), "{}");
    for (position, lit) in [(0, [false, false]), (1, [true, false]), (2, [false, true]), (0, [false, false])] {
        t.act(|device| Act::Turn { device, position }, selector);
        assert_eq!(lamps.map(|lamp| t.state(lamp) == State::Lit), lit, "position {position}");
    }
}

/// Nothing is asked of earth, and what has no symbol of its own is still not known.
#[test]
fn earth_is_known_and_a_black_box_is_not() {
    let mut b = Board::new();
    let earths = [K::Earth, K::Earthpe, K::Earthbar5, K::Earthbar10, K::Earthbar20, K::Earthfe, K::Frame].map(|key| b.place(1, key));
    let unknown = b.place(1, K::Blackbox);
    let t = Tried::of(&b.finish(), "{}");
    for c in earths {
        assert_eq!(t.kind(c), Some(&Kind::Passthrough));
    }
    assert_eq!(t.kind(unknown), None);
}
