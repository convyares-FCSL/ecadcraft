//! How fast a PLC goes, by what it says of its cycles.

use std::time::Duration;

use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::pace::Pace;
use ecad_plc_link::plan::Sending;
use ecad_plc_link::plc::CycleNames;
use ecad_plc_link::session::Session;
use ecad_plc_link::value::Value;

use crate::worked::{plc, session};

struct Cycling {
    time: FakeTime,
    plc: FakePlc,
    session: Session,
    count: u32,
}

impl Cycling {
    /// A PLC with a task of 10 ms that has done `count` cycles, at rest after its first round.
    fn from(count: u32) -> Cycling {
        let time = FakeTime::new();
        let plc = plc(&time);
        plc.tell_cycles(CycleNames { count: "SYS.count".to_owned(), length: "SYS.length".to_owned(), unit: Duration::from_nanos(100) });
        plc.add("SYS.count", Value::Udint(count));
        plc.add("SYS.length", Value::Udint(100_000));
        let session = session(&plc, &time, Sending::Changes);
        assert!(time.at_rest());
        Cycling { time, plc, session, count }
    }

    /// So many rounds of 100 ms, with so many cycles in each. Its pace after each.
    fn rounds(&mut self, rounds: usize, cycles: u32) -> Vec<Option<Pace>> {
        let round = |_| {
            self.count = self.count.wrapping_add(cycles);
            self.plc.add("SYS.count", Value::Udint(self.count));
            assert!(self.time.step());
            self.session.latest().pace
        };
        (0..rounds).map(round).collect()
    }
}

fn near(pace: Option<Pace>, speed: f64) -> bool {
    pace.is_some_and(|pace| (pace.speed - speed).abs() < 0.001)
}

#[test]
fn the_speed_is_the_mean_of_two_seconds_and_not_told_before() {
    // The count passes its largest number on the way.
    let mut plc = Cycling::from(u32::MAX - 50);
    let first = plc.rounds(20, 10);
    assert!(first[..19].iter().all(Option::is_none), "{first:?}");
    assert!(near(first[19], 1.0), "{first:?}");
    let slower = plc.rounds(20, 1);
    assert!(near(slower[9], 0.55) && near(slower[19], 0.1), "{slower:?}");
    let stands = plc.rounds(20, 0);
    assert_eq!(stands[19].map(|pace| pace.speed), Some(0.0));
}

#[test]
fn it_is_slow_after_three_seconds_under_and_until_it_is_well_over() {
    let mut plc = Cycling::from(0);
    let is_slow = |paces: &[Option<Pace>]| paces.iter().map(|pace| pace.is_some_and(|pace| pace.is_slow)).collect::<Vec<_>>();
    plc.rounds(20, 10);
    // Two seconds under: not long enough.
    let short = plc.rounds(20, 5);
    assert!(!is_slow(&short).contains(&true), "{short:?}");
    plc.rounds(20, 10);
    let long = is_slow(&plc.rounds(60, 5));
    let from = long.iter().position(|slow| *slow).unwrap();
    // It is under 0.7 from the 13th round on, and slow 30 rounds later.
    assert_eq!((from, long[from..].contains(&false)), (42, false));
    // At 0.7 it is slow still, and at 0.8 no more.
    assert!(!is_slow(&plc.rounds(40, 7)).contains(&false));
    assert_eq!(is_slow(&plc.rounds(20, 8)).last(), Some(&false));
    assert!(!is_slow(&plc.rounds(40, 7)).contains(&true), "between the two it stays what it was");
}

#[test]
fn a_restart_begins_the_measuring_anew() {
    let mut plc = Cycling::from(5_000);
    assert!(near(plc.rounds(20, 10)[19], 1.0));
    // The count goes back without the connection noticing.
    plc.count = 0;
    let after = plc.rounds(21, 10);
    assert!(after[..20].iter().all(Option::is_none) && near(after[20], 1.0), "{after:?}");
    plc.plc.restart();
    assert!(plc.time.step());
    assert_eq!(plc.session.latest().pace, None, "nothing is known of a PLC that is lost");
}

#[test]
fn a_plc_without_these_names_has_no_speed_and_works() {
    let time = FakeTime::new();
    let plc = plc(&time);
    plc.tell_cycles(CycleNames { count: "SYS.count".to_owned(), length: "SYS.length".to_owned(), unit: Duration::from_nanos(100) });
    plc.add("SYS.count", Value::Udint(1));
    let session = session(&plc, &time, Sending::Changes);
    for _ in 0..30 {
        assert!(time.step());
    }
    let latest = session.latest();
    assert_eq!((latest.pace, latest.values.len()), (None, 2));
}
