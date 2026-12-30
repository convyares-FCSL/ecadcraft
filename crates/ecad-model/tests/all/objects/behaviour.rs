//! What a symbol, a part and a device say of what a device does: once each, and states that can be told apart.

use ecad_model::geometry::units::{Amps, Current, RatedVoltage, Volts};
use ecad_model::objects::behaviour::{Behaviour, Figures, Function, FunctionKind, Said, SaidFunction, SymbolStates};
use ecad_model::objects::devices::{Breaker, Load, Operator, Protection, Sensor, Switching, TripCurve};
use ecad_model::objects::devices::{PowerSupply, Psu};
use ecad_model::objects::plc::{AnalogSignal, Signal};
use ecad_model::{DeviceType, Graphic, Primitive, Pt};

fn figures() -> Figures {
    let volts = RatedVoltage { volts: Volts(24.0), current: Current::Dc };
    Figures { voltage: Some(volts), gives: Some(volts), rated_amps: Some(Amps(6.0)), curve: Some(TripCurve::C), ..Figures::default() }
}

/// The type of `t` with nothing typed.
fn blank_of(t: &DeviceType) -> DeviceType {
    match t {
        DeviceType::Switching(_) => DeviceType::Switching(Switching { operator: Operator::Coil(Default::default()), ..Default::default() }),
        DeviceType::Protection(p) => DeviceType::Protection(p.kind().empty()),
        DeviceType::Sensor(_) => DeviceType::Sensor(Default::default()),
        DeviceType::Load(_) => DeviceType::Load(Default::default()),
        DeviceType::PowerSupply(_) => DeviceType::PowerSupply(PowerSupply::Psu(Psu::default())),
        _ => panic!("{t:?}"),
    }
}

/// What a type stores as its own rating is what may not be said beside it, field by field.
#[test]
fn no_figure_can_stand_in_two_places_on_one_object() {
    let volts = figures().voltage;
    let coil = ecad_model::objects::devices::Control { voltage: volts, ..Default::default() };
    let types = [
        DeviceType::Switching(Switching { operator: Operator::Coil(coil), ..Default::default() }),
        DeviceType::Protection(Protection::Mcb(Breaker { rated_current: Some(Amps(6.0)), curve: Some(TripCurve::C), ..Default::default() })),
        DeviceType::Sensor(Box::new(Sensor { supply: volts, signal: Some(Signal::AnalogIn(AnalogSignal::Current4To20)), ..Default::default() })),
        DeviceType::Load(Load { rated_voltage: volts, rated_current: Some(Amps(2.0)), ..Default::default() }),
        DeviceType::PowerSupply(PowerSupply::Psu(Psu { input: volts, output: volts, output_current: Some(Amps(6.0)), ..Default::default() })),
    ];
    for t in types {
        let typed = Figures::typed_as(&t);
        assert_ne!(typed, Figures::default(), "{t:?} has figures of its own");
        let said = Said { main: SaidFunction { kind: None, figures: typed.clone() }, ..Said::default() };
        assert!(said.problem_on(&t).is_some(), "refused beside {t:?}");
        let on_symbol = Behaviour { main: Function { figures: typed.clone(), ..Function::default() }, ..Behaviour::default() };
        assert!(on_symbol.problem(&[], &t).is_some());
        let mut blank = blank_of(&t);
        assert_eq!((typed.clone().type_into(&mut blank), Figures::typed_as(&blank)), (Figures::default(), typed.clone()), "it goes where it is read");
        assert_eq!(typed.without_typed(&t), Figures::default(), "each of them has its field in {t:?}");
    }
    let said = Said { main: SaidFunction { kind: Some(FunctionKind::Timer), figures: figures() }, ..Said::default() };
    assert_eq!(said.problem_on(&DeviceType::General), None, "a type with no fields for them");
}

fn line(y: f64) -> Graphic {
    Primitive::Line { a: Pt::new(0.0, y), b: Pt::new(5.0, y) }.into()
}

#[test]
fn a_graphic_put_in_before_a_hidden_one_changes_nothing_of_what_is_hidden() {
    let hidden = Graphic { hidden_in: vec!["on".parse().unwrap()], ..line(1.0) };
    let mut graphics = vec![line(0.0), hidden.clone()];
    graphics.insert(0, line(2.0));
    graphics.swap(1, 2);
    let hides: Vec<&Graphic> = graphics.iter().filter(|g| !g.hidden_in.is_empty()).collect();
    assert_eq!(hides, [&hidden]);
    let text = serde_json::to_string(&graphics).unwrap();
    assert_eq!(serde_json::from_str::<Vec<Graphic>>(&text).unwrap(), graphics);
    assert_eq!(serde_json::to_value(&graphics[0]).unwrap(), serde_json::to_value(&graphics[0].shape).unwrap(), "a plain one is its shape alone");
}

#[test]
fn no_two_states_of_one_function_hold_at_once() {
    let behaviour: Behaviour =
        serde_json::from_str(r#"{"main": {"kind": "selector", "figures": {"positions": 2}}, "further": {"lamp": {"kind": "lamp"}}}"#).unwrap();
    let why = |list: &str| serde_json::from_str::<SymbolStates>(&format!(r#"{{"list": [{list}]}}"#)).unwrap().problem(&[], &behaviour);
    let left = r#"{"key": "left", "name": "Left", "when": {"position": 0}}"#;
    let right = r#"{"key": "right", "name": "Right", "when": {"position": 1}}"#;
    let lit = r#"{"key": "lit", "name": "Lit", "when": "worked", "function": "lamp"}"#;
    assert_eq!(why(&[left, right, lit].join(",")), None);
    let again = left.replace("\"left\"", "\"again\"");
    let worked = r#"{"key": "on", "name": "On", "when": "worked"}"#;
    let third = r#"{"key": "third", "name": "Third", "when": {"position": 2}}"#;
    let gone = lit.replace("\"lamp\"", "\"horn\"");
    for wrong in [[left, again.as_str()], [left, worked], [left, left], [left, third], [left, gone.as_str()]] {
        assert!(why(&wrong.join(",")).is_some(), "{wrong:?}");
    }
    let shown = SymbolStates::default().problem(&[Graphic { hidden_in: vec!["on".parse().unwrap()], ..line(0.0) }], &behaviour);
    assert!(shown.is_some(), "hidden in a state the symbol does not have");
}
