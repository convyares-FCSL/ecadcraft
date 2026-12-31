//! A session that goes well: what it writes and reads, and that the caller never waits.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ecad_plc_link::address::{Address, Approved};
use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::plan::{Plan, Sending};
use ecad_plc_link::plc::{Assignment, PlcConnection, PlcDriver, PlcReader, PlcState, Trouble, VariableKind};
use ecad_plc_link::session::{Refused, Session, Standing};
use ecad_plc_link::value::{Value, ValueType};

use crate::worked::{ADDRESS, TIMING, approved, ends, level, plc, reads, session, start, writes};

#[test]
fn values_go_to_the_plc_and_its_answers_come_back_in_the_order_of_the_plan() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let session = session(&plc, &time, Sending::Changes);
    session.give(&[start(true), level(120)]).unwrap();
    assert!(time.step());
    plc.add("GVL.motor", Value::Bool(true));
    assert!(time.step());

    assert_eq!(plc.value("GVL.start"), Some(Value::Bool(true)));
    assert_eq!(plc.value("GVL.level"), Some(Value::Int(120)));
    let latest = session.latest();
    assert_eq!(latest.standing, Standing::Working);
    assert_eq!(latest.values, [Assignment::new("GVL.motor", Value::Bool(true)), Assignment::new("GVL.speeds[2]", Value::Real(1.5))]);
    assert_eq!(plc.connected_to(), [ADDRESS.parse::<Address>().unwrap()]);
}

#[test]
fn nothing_is_written_that_was_not_given_and_only_changes_are_written_again() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let session = session(&plc, &time, Sending::Changes);
    assert!(time.step());
    assert_eq!(plc.written(), []);
    session.give(&[start(true)]).unwrap();
    assert!(time.step() && time.step());
    assert_eq!(plc.written(), [start(true)]);
    session.give(&[start(true), level(4)]).unwrap();
    assert!(time.step());
    assert_eq!(plc.written(), [start(true), level(4)]);
}

#[test]
fn everything_given_is_written_each_round_when_the_plan_says_so() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let session = session(&plc, &time, Sending::Everything);
    assert!(time.at_rest());
    session.give(&[start(true)]).unwrap();
    assert!(time.step());
    plc.add("GVL.start", Value::Bool(false));
    assert!(time.step());
    assert_eq!(plc.written(), [start(true), start(true)]);
    assert_eq!(plc.value("GVL.start"), Some(Value::Bool(true)));
}

#[test]
fn a_value_that_is_not_for_the_plan_is_refused_and_takes_the_others_with_it() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let session = session(&plc, &time, Sending::Changes);
    let wrong = [start(true), Assignment::new("GVL.other", Value::Dint(1)), Assignment::new("GVL.level", Value::Uint(1))];
    let refused = session.give(&wrong).unwrap_err().0;
    let expected = [
        Refused::NotListed("GVL.other".to_owned()),
        Refused::OtherType { name: "GVL.level".to_owned(), wanted: ValueType::Int, given: ValueType::Uint },
    ];
    assert_eq!(refused, expected);
    assert!(session.give(&[Assignment::new("GVL.motor", Value::Bool(true))]).is_err(), "a name that is only read");
    assert!(time.step() && time.step());
    assert_eq!(plc.written(), []);
    assert_eq!(plc.value("GVL.other"), Some(Value::Dint(5)));
}

#[test]
fn the_age_counts_from_the_question() {
    let time = FakeTime::new();
    let plc = plc(&time);
    plc.answer_slowly(Duration::from_millis(40));
    let session = session(&plc, &time, Sending::Changes);
    assert!(time.at_rest());
    let latest = session.latest();
    assert_eq!((latest.age, latest.took), (Some(Duration::from_millis(40)), Some(Duration::from_millis(40))));
    time.advance(Duration::from_millis(500));
    assert_eq!(session.latest().age, Some(Duration::from_millis(540)));
}

#[test]
fn the_caller_goes_on_while_the_plc_does_not_answer() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let session = session(&plc, &time, Sending::Changes);
    assert!(time.at_rest());
    let before = session.latest();
    plc.hold();
    assert!(time.let_go() && plc.is_holding());
    // The call to the PLC is under way here, and stays so until it is released.
    session.give(&[start(true)]).unwrap();
    assert_eq!(session.latest().values, before.values);
    assert_eq!(session.latest().rounds, before.rounds);
    plc.release();
    assert!(time.at_rest());
    assert_eq!(session.latest().rounds, before.rounds + 1);
}

#[test]
fn stopping_ends_the_thread_and_nothing_is_written_after_it() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let resting = session(&plc, &time, Sending::Everything);
    assert!(time.at_rest());
    resting.give(&[start(true)]).unwrap();
    resting.stop();
    assert!(ends(&resting));
    assert_eq!(resting.latest().standing, Standing::Ended);
    assert_eq!(plc.written(), []);
}

#[test]
fn stopping_during_a_call_ends_after_that_call() {
    let time = FakeTime::new();
    let plc = plc(&time);
    plc.hold();
    let session = session(&plc, &time, Sending::Everything);
    session.give(&[start(true)]).unwrap();
    assert!(plc.is_holding());
    session.stop();
    assert!(!session.is_over());
    plc.release();
    assert!(ends(&session));
    assert_eq!(plc.written(), []);
}

#[test]
fn a_session_with_nothing_to_read_still_notices_a_stop_at_once() {
    let time = FakeTime::new();
    let plc: FakePlc = plc(&time);
    let plan = Plan::new(writes(), Vec::new(), TIMING, Sending::Changes).unwrap();
    let session = Session::start(Box::new(plc.clone()), approved(), plan, Box::new(time.clone())).unwrap();
    assert!(time.at_rest());
    assert_eq!(session.latest().standing, Standing::Working);
    plc.set_state(PlcState::Stopped);
    assert!(time.step());
    assert_eq!(session.latest().standing, Standing::Broken(Trouble::NotRunning(PlcState::Stopped)));
}

/// A driver that is gone when its last copy is.
struct Counted {
    _alive: Arc<()>,
    plc: FakePlc,
}

impl PlcDriver for Counted {
    fn connect(&mut self, to: &Approved) -> Result<Box<dyn PlcConnection>, Trouble> {
        self.plc.connect(to)
    }

    fn look(&mut self, at: Address) -> Result<Box<dyn PlcReader>, Trouble> {
        self.plc.look(at)
    }
}

#[test]
fn looking_needs_no_approval_and_writes_nothing() {
    let time = FakeTime::new();
    let mut plc: FakePlc = plc(&time);
    let address = ADDRESS.parse::<Address>().unwrap();
    let mut reader = plc.look(address.clone()).unwrap();
    assert_eq!(reader.state(), Ok(PlcState::Running));
    let names = reader.names().unwrap();
    let level = names.iter().find(|variable| variable.name == "GVL.level").unwrap();
    assert_eq!(level.kind, VariableKind::Usable(ValueType::Int));
    let values = reader.read(&[ecad_plc_link::plc::Channel::new("GVL.level", ValueType::Int)]);
    assert_eq!(values.unwrap().len(), 1);
    assert_eq!((plc.looked_at(), plc.connected_to(), plc.written()), (vec![address], Vec::new(), Vec::new()));
}

#[test]
fn a_dropped_session_ends_and_lets_go_of_its_driver() {
    let time = FakeTime::new();
    let alive = Arc::new(());
    let plan = Plan::new(Vec::new(), reads(), TIMING, Sending::Changes).unwrap();
    let driver = Counted { _alive: Arc::clone(&alive), plc: plc(&time) };
    let session = Session::start(Box::new(driver), approved(), plan, Box::new(time.clone())).unwrap();
    assert!(time.at_rest());
    drop(session);
    let started = Instant::now();
    while Arc::strong_count(&alive) > 1 {
        assert!(started.elapsed() < Duration::from_secs(20), "the thread still has its driver");
        std::thread::yield_now();
    }
}
