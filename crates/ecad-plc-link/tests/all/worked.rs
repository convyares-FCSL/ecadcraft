//! A session on a PLC in memory, as the tests start one.

use std::time::{Duration, Instant};

use ecad_plc_link::address::{Address, Approved};
use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::plan::{Plan, Sending, Timing};
use ecad_plc_link::plc::{Assignment, Channel};
use ecad_plc_link::session::Session;
use ecad_plc_link::value::{Value, ValueType};

pub(crate) const ADDRESS: &str = "10.0.0.1.1.1:851";

pub(crate) const TIMING: Timing = Timing { round: Duration::from_millis(100), state: Duration::from_millis(300), again: Duration::from_secs(2) };

pub(crate) fn approved() -> Approved {
    let address: Address = ADDRESS.parse().unwrap();
    Approved::by_person(address, ADDRESS).unwrap()
}

/// A PLC with two inputs and two outputs of a program, and one variable that is nobody's business.
pub(crate) fn plc(time: &FakeTime) -> FakePlc {
    let plc = FakePlc::new(time);
    plc.add("GVL.start", Value::Bool(false));
    plc.add("GVL.level", Value::Int(0));
    plc.add("GVL.motor", Value::Bool(false));
    plc.add("GVL.speeds[2]", Value::Real(1.5));
    plc.add("GVL.other", Value::Dint(5));
    plc
}

pub(crate) fn writes() -> Vec<Channel> {
    vec![Channel::new("GVL.start", ValueType::Bool), Channel::new("GVL.level", ValueType::Int)]
}

pub(crate) fn reads() -> Vec<Channel> {
    vec![Channel::new("GVL.motor", ValueType::Bool), Channel::new("GVL.speeds[2]", ValueType::Real)]
}

pub(crate) fn session(plc: &FakePlc, time: &FakeTime, sending: Sending) -> Session {
    let plan = Plan::new(writes(), reads(), TIMING, sending).unwrap();
    Session::start(Box::new(plc.clone()), approved(), plan, Box::new(time.clone())).unwrap()
}

pub(crate) fn start(on: bool) -> Assignment {
    Assignment::new("GVL.start", Value::Bool(on))
}

pub(crate) fn level(number: i16) -> Assignment {
    Assignment::new("GVL.level", Value::Int(number))
}

/// Whether the thread of the session ends, in far less time than a test may take.
pub(crate) fn ends(session: &Session) -> bool {
    let started = Instant::now();
    while !session.is_over() {
        if started.elapsed() > Duration::from_secs(20) {
            return false;
        }
        std::thread::yield_now();
    }
    true
}
