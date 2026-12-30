//! What a plan accepts, and what of it a PLC can offer.

use ecad_plc_link::fake::FakeTime;
use ecad_plc_link::plan::{Direction, LeftOut, Plan, PlanFault, Sending, Why};
use ecad_plc_link::plc::{Assignment, Channel, Wanted};
use ecad_plc_link::session::{Refused, Session};
use ecad_plc_link::value::{Value, ValueType};

use crate::worked::{TIMING, approved, plc};

#[test]
fn a_name_twice_in_one_list_is_refused_whatever_its_capitals() {
    let twice = vec![Channel::new("GVL.a", ValueType::Bool), Channel::new("gvl.A", ValueType::Bool)];
    let once = vec![Channel::new("GVL.a", ValueType::Bool)];
    assert_eq!(Plan::new(twice.clone(), Vec::new(), TIMING, Sending::Changes), Err(PlanFault::Twice("gvl.A".to_owned())));
    assert!(Plan::new(Vec::new(), twice, TIMING, Sending::Changes).is_err());
    assert!(Plan::new(once.clone(), once, TIMING, Sending::Changes).is_ok());
}

#[test]
fn a_name_the_plc_can_not_offer_is_listed_with_its_reason_and_the_others_work() {
    let time = FakeTime::new();
    let plc = plc(&time);
    plc.add_constant("GVL.fixed", Value::Int(3));
    plc.add_not_usable("GVL.text", "STRING(80)", 81);
    let writes = vec![
        Channel::new("gvl.START", ValueType::Bool),
        Channel::new("GVL.gone", ValueType::Bool),
        Channel::new("GVL.level", ValueType::Uint),
        Channel::new("GVL.fixed", ValueType::Int),
    ];
    let reads = vec![Channel::new("GVL.text", ValueType::Usint), Channel::new("gvl.OTHER", ValueType::Dint)];
    let plan = Plan::new(writes, reads, TIMING, Sending::Changes).unwrap();
    let session = Session::start(Box::new(plc.clone()), approved(), plan, Box::new(time.clone())).unwrap();
    let given = [
        Assignment::new("GVL.start", Value::Bool(true)),
        Assignment::new("GVL.gone", Value::Bool(true)),
        Assignment::new("GVL.level", Value::Uint(9)),
        Assignment::new("GVL.fixed", Value::Int(9)),
    ];
    session.give(&given).unwrap();
    assert!(time.step() && time.step());

    let left = |name: &str, direction, why| LeftOut { name: name.to_owned(), direction, why };
    let expected = [
        left("GVL.gone", Direction::Write, Why::Missing),
        left("GVL.level", Direction::Write, Why::OtherType { wanted: ValueType::Uint, found: ValueType::Int }),
        left("GVL.fixed", Direction::Write, Why::Constant),
        left("GVL.text", Direction::Read, Why::NotUsable { found: "STRING(80)".to_owned() }),
    ];
    let latest = session.latest();
    assert_eq!(latest.left_out, expected);
    assert_eq!(latest.values, [Assignment::new("gvl.OTHER", Value::Dint(5))], "with the name as the plan has it");
    assert_eq!(plc.written(), [Assignment::new("GVL.start", Value::Bool(true))], "with the name as the PLC has it");
}

#[test]
fn a_name_that_may_have_several_types_takes_the_one_the_plc_has() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let numbers = |name: &str| Wanted { name: name.to_owned(), kinds: vec![ValueType::Int, ValueType::Real] };
    let plan = Plan::of_any_type(vec![numbers("gvl.level"), numbers("GVL.start")], vec![numbers("GVL.speeds[2]")], TIMING, Sending::Changes);
    let session = Session::start(Box::new(plc.clone()), approved(), plan.unwrap(), Box::new(time.clone())).unwrap();
    assert!(time.at_rest());
    let latest = session.latest();
    let why = Why::NoneOf { wanted: vec![ValueType::Int, ValueType::Real], found: ValueType::Bool };
    assert_eq!(latest.left_out, [LeftOut { name: "GVL.start".to_owned(), direction: Direction::Write, why }]);
    assert_eq!(latest.writes, [Channel::new("gvl.level", ValueType::Int)]);
    assert_eq!(latest.values, [Assignment::new("GVL.speeds[2]", Value::Real(1.5))]);
    let refused = session.give(&[Assignment::new("GVL.level", Value::Bool(true))]).unwrap_err().0;
    assert_eq!(refused, [Refused::NoneOf { name: "GVL.level".to_owned(), given: ValueType::Bool }]);

    // Another program has another type: what was given for the old one is not written, and the next value is.
    session.give(&[Assignment::new("GVL.level", Value::Int(5))]).unwrap();
    assert!(time.step());
    plc.restart();
    plc.add("GVL.level", Value::Real(0.5));
    assert!(time.step() && time.step());
    assert_eq!((plc.value("GVL.level"), session.latest().writes), (Some(Value::Real(0.5)), vec![Channel::new("gvl.level", ValueType::Real)]));
    session.give(&[Assignment::new("GVL.level", Value::Real(2.5))]).unwrap();
    assert!(time.step());
    assert_eq!(plc.value("GVL.level"), Some(Value::Real(2.5)));
    assert!(session.names().iter().any(|variable| variable.name == "GVL.other"));
}
