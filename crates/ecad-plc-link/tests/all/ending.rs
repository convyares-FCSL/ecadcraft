//! A session that takes back what it wrote before it ends.

use std::time::Duration;

use ecad_plc_link::fake::{FakePlc, FakeTime, TIMEOUT};
use ecad_plc_link::plan::{Plan, Sending};
use ecad_plc_link::plc::{Assignment, PlcState, Trouble};
use ecad_plc_link::session::{End, Session, Standing};
use ecad_plc_link::value::Value;

use crate::worked::{TIMING, approved, ends, level, plc, reads, session, start, writes};

const WITHIN: Duration = Duration::from_secs(10);

/// A session that wrote both its values, at rest.
fn wrote(time: &FakeTime) -> (FakePlc, Session) {
    let plc = plc(time);
    let session = session(&plc, time, Sending::Changes);
    session.give(&[start(true), level(7)]).unwrap();
    assert!(time.step() && time.step());
    assert_eq!(plc.written(), [start(true), level(7)]);
    (plc, session)
}

fn inputs(plc: &FakePlc) -> [Option<Value>; 2] {
    ["GVL.start", "GVL.level"].map(|name| plc.value(name))
}

const OFF: [Option<Value>; 2] = [Some(Value::Bool(false)), Some(Value::Int(0))];
const ON: [Option<Value>; 2] = [Some(Value::Bool(true)), Some(Value::Int(7))];

#[test]
fn the_last_round_writes_nought_to_what_was_written_and_to_nothing_else() {
    let time = FakeTime::new();
    let plc = plc(&time);
    plc.add("GVL.level", Value::Int(99));
    let session = session(&plc, &time, Sending::Everything);
    session.give(&[start(true)]).unwrap();
    assert!(time.step() && time.step());
    let ending = session.ending();
    assert_eq!(ending.how(), None);
    session.end(WITHIN);
    assert!(ends(&session));
    assert_eq!(ending.how(), Some(End::PutBack));
    assert_eq!(session.latest().standing, Standing::Ended);
    assert_eq!(inputs(&plc), [Some(Value::Bool(false)), Some(Value::Int(99))], "the level was never given a value");
    assert_eq!(plc.written().last(), Some(&start(false)));
    assert_eq!(plc.connected_to().len(), 1);
}

#[test]
fn the_end_is_told_when_the_session_is_gone() {
    let time = FakeTime::new();
    let (plc, session) = wrote(&time);
    let ending = session.ending();
    session.end(WITHIN);
    drop(session);
    assert_eq!(ending.wait(Duration::from_secs(20)), Some(End::PutBack));
    assert_eq!(inputs(&plc), OFF);
}

#[test]
fn a_session_that_is_stopped_or_wrote_nothing_does_nothing_more() {
    let time = FakeTime::new();
    let (plc, session) = wrote(&time);
    session.stop();
    session.end(WITHIN);
    assert!(ends(&session));
    assert_eq!((session.ending().how(), inputs(&plc)), (Some(End::LeftAsItWas), ON));

    let time = FakeTime::new();
    let plc = crate::worked::plc(&time);
    plc.fail_connecting(Some(Trouble::NotStarted));
    let session = crate::worked::session(&plc, &time, Sending::Changes);
    session.give(&[start(true)]).unwrap();
    assert!(time.at_rest());
    session.end(WITHIN);
    assert!(ends(&session));
    assert_eq!((session.ending().how(), plc.written()), (Some(End::PutBack), Vec::<Assignment>::new()));
}

#[test]
fn a_connection_that_is_void_or_gone_is_made_once_more_for_it() {
    // It is void at the moment of the last write, or was found so the round before.
    for is_known in [false, true] {
        let time = FakeTime::new();
        let (plc, session) = wrote(&time);
        plc.restart();
        assert!(!is_known || time.step());
        session.end(WITHIN);
        assert!(ends(&session));
        assert_eq!((session.ending().how(), inputs(&plc)), (Some(End::PutBack), OFF), "{is_known}");
    }
}

#[test]
fn a_stopped_plc_is_put_back_too() {
    let time = FakeTime::new();
    let (plc, session) = wrote(&time);
    plc.set_state(PlcState::Stopped);
    while session.latest().standing == Standing::Working {
        assert!(time.step());
    }
    session.end(WITHIN);
    assert!(ends(&session));
    assert_eq!((session.ending().how(), inputs(&plc)), (Some(End::PutBack), OFF));
}

#[test]
fn a_plc_that_is_gone_is_told_and_the_end_comes_all_the_same() {
    let time = FakeTime::new();
    let (plc, session) = wrote(&time);
    plc.go_away_after(0);
    session.end(WITHIN);
    assert!(ends(&session));
    assert_eq!((session.ending().how(), inputs(&plc)), (Some(End::NotPutBack(Trouble::GoneAway)), ON));
}

#[test]
fn nothing_new_is_begun_when_the_time_is_up() {
    let time = FakeTime::new();
    let (plc, session) = wrote(&time);
    // A round is under way when the end is asked for, and takes longer than the end may.
    plc.hold();
    assert!(time.let_go() && plc.is_holding());
    session.end(Duration::from_millis(500));
    plc.answer_slowly(TIMEOUT);
    plc.release();
    assert!(ends(&session));
    assert_eq!((session.ending().how(), inputs(&plc)), (Some(End::NotPutBack(Trouble::GoneAway)), ON));
}

#[test]
fn a_name_that_is_gone_from_the_plc_is_no_failure() {
    let time = FakeTime::new();
    let (plc, session) = wrote(&time);
    plc.remove("GVL.level");
    session.end(WITHIN);
    assert!(ends(&session));
    assert_eq!((session.ending().how(), plc.value("GVL.start")), (Some(End::PutBack), Some(Value::Bool(false))));
}

#[test]
fn the_next_session_connects_only_when_the_one_before_is_over() {
    let time = FakeTime::new();
    let (plc, first) = wrote(&time);
    plc.hold();
    assert!(time.let_go() && plc.is_holding());
    first.end(WITHIN);
    let next_time = FakeTime::new();
    let plan = Plan::new(writes(), reads(), TIMING, Sending::Changes).unwrap();
    let next = Session::start_after(Some(first.ending()), Box::new(plc.clone()), approved(), plan, Box::new(next_time.clone())).unwrap();
    next.give(&[start(true)]).unwrap();
    assert_eq!((next.latest().standing, plc.connected_to().len()), (Standing::Connecting, 1));
    plc.release();
    assert!(next_time.at_rest());
    assert_eq!(first.ending().how(), Some(End::PutBack));
    assert_eq!(inputs(&plc), [Some(Value::Bool(true)), Some(Value::Int(0))], "the last round came first");
    // One that is ended while it waits is over only after the one it waits for, so that a third would wait for both.
    let waits = Plan::new(writes(), reads(), TIMING, Sending::Changes).unwrap();
    let last = Session::start_after(Some(next.ending()), Box::new(plc.clone()), approved(), waits, Box::new(FakeTime::new())).unwrap();
    last.end(WITHIN);
    assert!(!last.is_over());
    next.end(WITHIN);
    assert!(ends(&last));
    assert_eq!(next.ending().how(), Some(End::PutBack));
    assert_eq!((last.ending().how(), plc.connected_to().len()), (Some(End::PutBack), 2));
}
