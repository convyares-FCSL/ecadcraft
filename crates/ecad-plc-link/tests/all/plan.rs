//! What a plan accepts, and what of it a PLC can offer.

use ecad_plc_link::fake::FakeTime;
use ecad_plc_link::plan::{Direction, LeftOut, Plan, PlanFault, Sending, Why};
use ecad_plc_link::plc::{Assignment, Channel};
use ecad_plc_link::session::Session;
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
