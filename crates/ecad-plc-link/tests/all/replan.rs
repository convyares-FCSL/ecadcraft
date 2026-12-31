//! A session that is given another plan on its way, and what is left in the PLC when it stops.

use std::time::Duration;

use ecad_plc_link::fake::FakeTime;
use ecad_plc_link::plan::{Plan, Sending};
use ecad_plc_link::plc::{Assignment, Channel};
use ecad_plc_link::session::{End, Standing};
use ecad_plc_link::value::{Value, ValueType};

use crate::worked::{TIMING, level, plc, reads, session, start, writes};

const WITHIN: Duration = Duration::from_secs(10);

#[test]
fn another_plan_goes_on_with_the_connection_and_what_it_writes_no_more_is_nought() {
    let time = FakeTime::new();
    let plc = plc(&time);
    plc.add("GVL.valve", Value::Bool(false));
    let session = session(&plc, &time, Sending::Everything);
    session.give(&[start(true), level(7)]).unwrap();
    assert!(time.step() && time.step());
    let other = vec![Channel::new("GVL.level", ValueType::Int), Channel::new("GVL.valve", ValueType::Bool)];
    session.replan(Plan::new(other, vec![Channel::new("GVL.motor", ValueType::Bool)], TIMING, Sending::Everything).unwrap());
    assert!(session.give(&[start(true)]).is_err(), "it may write that no more");
    assert!(time.step());
    assert_eq!([plc.value("GVL.start"), plc.value("GVL.level")], [Some(Value::Bool(false)), Some(Value::Int(7))]);
    assert_eq!(session.latest().values, [Assignment::new("GVL.motor", Value::Bool(false))]);
    let count = plc.written().iter().filter(|given| given.name == "GVL.start").count();
    session.give(&[level(8), Assignment::new("GVL.valve", Value::Bool(true))]).unwrap();
    assert!(time.step() && time.step());
    assert_eq!([plc.value("GVL.valve"), plc.value("GVL.level")], [Some(Value::Bool(true)), Some(Value::Int(8))]);
    assert_eq!(plc.written().iter().filter(|given| given.name == "GVL.start").count(), count, "0 once, and then left alone");
    assert_eq!(plc.connected_to().len(), 1);
}

#[test]
fn a_name_that_a_plan_let_go_while_the_plc_was_gone_is_nought_once_it_is_back() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let session = session(&plc, &time, Sending::Everything);
    session.give(&[start(true)]).unwrap();
    assert!(time.step() && time.step());
    plc.go_away_after(0);
    assert!(time.step());
    session.replan(Plan::new(Vec::new(), reads(), TIMING, Sending::Everything).unwrap());
    assert!(time.step());
    assert_eq!(plc.value("GVL.start"), Some(Value::Bool(true)));
    plc.come_back();
    assert!(time.step());
    assert_eq!(plc.value("GVL.start"), Some(Value::Bool(false)));
}

#[test]
fn a_paused_session_leaves_everything_and_takes_it_back_at_its_end() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let session = session(&plc, &time, Sending::Everything);
    session.give(&[start(true), level(7)]).unwrap();
    assert!(time.step() && time.step());
    session.pause();
    assert!(time.let_go());
    let settled = || std::thread::sleep(Duration::from_millis(20));
    settled();
    let (read, written) = (plc.read_count(), plc.written().len());
    plc.add("GVL.motor", Value::Bool(true));
    session.give(&[level(8)]).unwrap();
    settled();
    assert_eq!((plc.read_count(), plc.written().len()), (read, written), "nothing goes over");

    // What another plan has no more is 0 at once, and the rest stays.
    session.replan(Plan::new(writes()[1..].to_vec(), reads(), TIMING, Sending::Everything).unwrap());
    settled();
    assert_eq!([plc.value("GVL.start"), plc.value("GVL.level")], [Some(Value::Bool(false)), Some(Value::Int(7))]);
    assert_eq!(plc.read_count(), read);

    session.resume(Plan::new(writes(), reads(), TIMING, Sending::Everything).unwrap());
    assert!(time.at_rest());
    let latest = session.latest();
    assert_eq!((latest.standing, latest.rounds, latest.values[0].value), (Standing::Working, 1, Value::Bool(true)));
    session.give(&[level(9)]).unwrap();
    assert!(time.step());
    assert_eq!((plc.value("GVL.level"), plc.connected_to().len()), (Some(Value::Int(9)), 1));

    session.pause();
    assert!(time.let_go());
    let ending = session.ending();
    session.end(WITHIN);
    assert_eq!(ending.wait(Duration::from_secs(20)), Some(End::PutBack));
    assert_eq!(plc.value("GVL.level"), Some(Value::Int(0)));
}

#[test]
fn a_variable_that_comes_while_the_program_runs_is_used_without_a_break() {
    let time = FakeTime::new();
    let plc = plc(&time);
    plc.remove("GVL.start");
    let session = session(&plc, &time, Sending::Everything);
    session.give(&[start(true)]).unwrap();
    assert!(time.step() && time.step());
    assert_eq!(session.latest().left_out.len(), 1);
    plc.add("GVL.start", Value::Bool(false));
    (0..4).for_each(|_| assert!(time.step() && session.latest().standing == Standing::Working));
    assert_eq!((plc.value("GVL.start"), session.latest().left_out.len()), (Some(Value::Bool(true)), 0));
    assert_eq!(plc.connected_to().len(), 1);
}

#[test]
fn a_round_under_way_does_not_speak_for_the_plan_that_comes_after_it() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let session = session(&plc, &time, Sending::Everything);
    assert!(time.at_rest());
    plc.hold();
    assert!(time.let_go() && plc.is_holding());
    session.pause();
    let level_read = vec![Channel::new("GVL.level", ValueType::Int)];
    session.resume(Plan::new(Vec::new(), level_read, TIMING, Sending::Everything).unwrap());
    assert_eq!(session.latest().standing, Standing::Connecting);
    plc.release();
    assert!(time.at_rest());
    let latest = session.latest();
    let names: Vec<&str> = latest.values.iter().map(|given| given.name.as_str()).collect();
    assert_eq!((latest.standing, latest.rounds, names), (Standing::Working, 1, vec!["GVL.level"]));
}
