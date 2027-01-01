//! Kinds that the drawing says itself: of a symbol, a part and a device, and which of them holds.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::objects::behaviour::{Figures, FunctionKind, Said, SaidFunction, TimerFunction};
use ecad_model::objects::parts::PartLine;
use ecad_model::{DeviceId, Document};
use ecad_simulation::model::{Kind, Moves, Unknown};
use ecad_simulation::run::State;
use ecad_simulation::script::Wrong;
use ecad_simulation::setup::Setup;
use ecad_simulation::setup::kinds::GivenKind;
use serde_json::json;

use super::given::kinds;
use super::grey::{Tried, safe_starter};
use super::reader::Board;

/// Stores each kind of `setup` with the symbol it is for.
pub(super) fn store(doc: &mut Document, setup: &str) {
    for form in Setup::from_json(setup).unwrap().kinds {
        let (id, d) = doc.definitions().iter().find(|(_, d)| form.of.name().eq_ignore_ascii_case(d.name.as_str())).unwrap();
        let (id, stored) = (*id, form.to_stored(d).unwrap());
        let again = GivenKind::of_symbol(&form.of, &ecad_model::Definition { behaviour: Box::new(stored.clone()), ..d.clone() });
        assert_eq!(again.as_ref(), Some(&form), "the form reads back as it was given");
        doc.edit_parts(|p| *p.definitions.get_mut(&id).unwrap().behaviour = stored);
    }
}

fn said(kind: Option<FunctionKind>, figures: Figures) -> Option<Box<Said>> {
    Some(Box::new(Said { main: SaidFunction { kind, figures, closed_in: Default::default() }, ..Said::default() }))
}

#[test]
fn the_starter_works_with_its_safety_relay_stored() {
    let mut s = safe_starter();
    store(&mut s.doc, &kinds().to_string());
    let mut t = Tried::of(&s.doc, "{}");
    assert_eq!((t.state(s.relay), t.state(s.contactors[0])), (State::WaitsForReset, State::Off));
    t.push(s.reset);
    assert_eq!((t.state(s.relay), s.contactors.map(|k| t.state(k))), (State::On, [State::PulledIn; 2]));
    t.push(s.stop);
    assert_eq!(t.state(s.relay), State::Off);
}

/// A box with a coil and a contact, stored as a relay.
fn relay_box() -> (Document, DeviceId) {
    let mut b = Board::new();
    b.dc_24v();
    let one = b.own(1, "box", &["1", "2", "3", "4"]);
    let mut doc = b.finish();
    let ways = json!([{"pole": "no", "points": ["3", "4"]}]);
    store(&mut doc, &json!({"kinds": [{"symbol": "box", "is": "relay", "coil": ["1", "2"], "ways": ways}]}).to_string());
    (doc, one)
}

fn time_of(t: &Tried, c: DeviceId) -> Option<(TimerFunction, u32)> {
    if let Some(Kind::Timer(timer)) = t.kind(c) { timer.time_ms.map(|ms| (timer.function, ms)) } else { None }
}

#[test]
fn the_device_comes_before_its_part_and_that_before_its_symbol() {
    let (mut doc, c) = relay_box();
    assert!(matches!(Tried::of(&doc, "{}").kind(c), Some(Kind::Coil(_))));
    let timer = Figures { timing: Some(TimerFunction::OnDelay), time_ms: Some(5_000), ..Figures::default() };
    doc.edit_parts(|p| {
        let device = p.devices.get_mut(&c).unwrap();
        let part = PartLine { behaviour: said(Some(FunctionKind::Timer), timer), ..PartLine::default() };
        device.main = Some(Box::new(part));
    });
    assert_eq!(time_of(&Tried::of(&doc, "{}"), c), Some((TimerFunction::OnDelay, 5_000)));
    // Each value by itself: the device's time with its part's function.
    let own = Figures { time_ms: Some(8_000), ..Figures::default() };
    doc.edit_parts(|p| p.devices.get_mut(&c).unwrap().behaviour = said(None, own));
    assert_eq!(time_of(&Tried::of(&doc, "{}"), c), Some((TimerFunction::OnDelay, 8_000)));
    // A kind given for the trial comes before all three.
    let name = Tried::of(&doc, "{}").name(c);
    let given = json!({"kinds": [{"device": name, "is": "button", "ways": [{"pole": "no", "points": ["3", "4"]}]}]});
    assert!(matches!(Tried::of(&doc, &given.to_string()).kind(c), Some(Kind::Hand(_))));
}

#[test]
fn a_kind_its_symbol_has_no_points_for_leaves_the_device_grey() {
    let (mut doc, c) = relay_box();
    doc.edit_parts(|p| p.devices.get_mut(&c).unwrap().behaviour = said(Some(FunctionKind::SafetyRelay), Figures::default()));
    let t = Tried::of(&doc, "{}");
    let device = &t.read.circuit.devices[t.part(c).0];
    assert!(device.kind.is_none() && device.ways.is_empty(), "nothing is left of the relay: {device:?}");
    assert_eq!(device.unknown, [Unknown::Misfit]);
}

#[test]
fn a_symbol_that_says_nothing_is_not_a_passthrough() {
    let mut b = Board::new();
    b.dc_24v();
    let c = b.own(1, "box", &["1", "2"]);
    let mut doc = b.finish();
    assert!(!Tried::of(&doc, "{}").read.circuit.devices.iter().any(|d| matches!(d.kind, Some(Kind::Passthrough))));
    store(&mut doc, &json!({"kinds": [{"symbol": "box", "is": "passthrough", "joins": [["1", "2"]]}]}).to_string());
    let t = Tried::of(&doc, "{}");
    assert_eq!(t.kind(c), Some(&Kind::Passthrough));
    assert!(t.read.circuit.joins.contains(&[t.point((c, "1")), t.point((c, "2"))]));
}

#[test]
fn a_contact_of_another_symbol_is_the_stored_kinds_too() {
    let mut b = Board::new();
    b.dc_24v();
    let c = b.own(1, "box", &["1", "2"]);
    b.add(1, K::No, c);
    let mut doc = b.finish();
    store(&mut doc, &json!({"kinds": [{"symbol": "box", "is": "relay", "coil": ["1", "2"]}]}).to_string());
    let t = Tried::of(&doc, "{}");
    let ways = &t.read.circuit.devices[t.part(c).0].ways;
    assert!(matches!(ways.as_slice(), [one] if one.moves == Moves::WithDevice && !one.closed_at_rest), "{ways:?}");
}

#[test]
fn a_label_that_stands_twice_on_the_symbol_is_refused() {
    let (doc, _) = relay_box();
    let mut d = doc.definitions().values().find(|d| d.name.as_str() == "box").unwrap().clone();
    d.connection_points[1].label = d.connection_points[0].label.clone();
    let form = json!({"kinds": [{"symbol": "box", "is": "relay", "coil": ["1", "9"]}]}).to_string();
    let form = Setup::from_json(&form).unwrap().kinds.remove(0);
    let not = |point: &str, is_twice| Wrong::NotOnSymbol { symbol: "box".into(), point: point.into(), is_twice };
    assert_eq!(form.to_stored(&d), Err(vec![not("1", true), not("9", false)]));
}
