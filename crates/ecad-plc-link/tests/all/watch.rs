//! A PLC that is only looked at.

use std::sync::Arc;

use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::plc::{PlcState, Trouble};
use ecad_plc_link::session::Standing;
use ecad_plc_link::value::Value;
use ecad_plc_link::watch::Watch;

use crate::worked::{ADDRESS, TIMING, plc};

fn watch(plc: &FakePlc, time: &FakeTime) -> Watch {
    let watch = Watch::start(Box::new(plc.clone()), ADDRESS.parse().unwrap(), TIMING, Box::new(time.clone())).unwrap();
    assert!(time.at_rest());
    watch
}

#[test]
fn it_knows_the_names_and_neither_reads_nor_writes_a_value() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let watch = watch(&plc, &time);
    assert!(time.step() && time.step());
    let seen = watch.latest();
    assert_eq!((seen.standing, seen.names.unwrap().len(), seen.took.is_some()), (Standing::Working, 5, true));
    assert_eq!((plc.read_count(), plc.written(), plc.connected_to()), (0, Vec::new(), Vec::new()));
    assert_eq!(plc.looked_at(), [watch.at()]);
}

#[test]
fn it_notices_another_program_a_stop_and_that_the_plc_is_gone_and_goes_on_by_itself() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let watch = watch(&plc, &time);
    let names = watch.latest().names.unwrap();
    assert!(time.step());
    assert!(Arc::ptr_eq(&names, &watch.latest().names.unwrap()), "the same as long as the program is");
    plc.add("GVL.new", Value::Bool(false));
    assert!(time.step());
    assert_eq!(watch.latest().names.unwrap().len(), 6);

    plc.set_state(PlcState::Stopped);
    assert!(time.step());
    assert_eq!(watch.latest().standing, Standing::Broken(Trouble::NotRunning(PlcState::Stopped)));
    plc.set_state(PlcState::Running);
    assert!(time.step());
    assert_eq!(watch.latest().standing, Standing::Working);

    plc.go_away_after(0);
    assert!(time.step() && time.step());
    let seen = watch.latest();
    assert_eq!((seen.standing, seen.names.unwrap().len()), (Standing::Broken(Trouble::GoneAway), 6));
    assert!(seen.broken_for.unwrap() >= TIMING.again);
    plc.come_back();
    plc.restart();
    assert!(time.step());
    assert_eq!((watch.latest().standing, watch.latest().broken_for), (Standing::Working, None));
}

#[test]
fn while_it_rests_it_asks_nothing() {
    let time = FakeTime::new();
    let plc = plc(&time);
    let watch = watch(&plc, &time);
    watch.rest(true);
    assert!(time.let_go());
    plc.set_state(PlcState::Stopped);
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(watch.latest().standing, Standing::Working);
    watch.rest(false);
    assert!(time.at_rest());
    assert_eq!(watch.latest().standing, Standing::Broken(Trouble::NotRunning(PlcState::Stopped)));
}
