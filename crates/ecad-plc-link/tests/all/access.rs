//! How an OPC UA server is connected to, and what is not tried again by itself.

use std::time::Duration;

use ecad_plc_link::access::{Access, Login, Password, PasswordInTheOpen, Security, ServerCertificate};
use ecad_plc_link::address::Approved;
use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::plan::{Direction, LeftOut, Plan, Sending, Timing, Why};
use ecad_plc_link::plc::{Channel, Trouble};
use ecad_plc_link::session::{End, Session, Standing};
use ecad_plc_link::value::{Value, ValueType};
use ecad_plc_link::watch::Watch;

const AT: &str = "opc.tcp://127.0.0.1:4840";

#[test]
fn a_password_goes_only_where_nobody_can_read_it_and_is_never_shown() {
    let user = || Login::User { name: "operator".into(), password: Password::new("only-here") };
    for security in [Security::Open, Security::Signed] {
        assert_eq!(Access::new(security, user(), None), Err(PasswordInTheOpen));
        assert!(Access::new(security, Login::Nobody, None).is_ok());
    }
    let access = Access::new(Security::SignedAndEncrypted, user(), None).unwrap();
    assert!(!format!("{access:?}").contains("only-here") && format!("{access:?}").contains("operator"));
}

#[test]
fn a_fingerprint_reads_as_the_tools_of_the_plcs_show_it() {
    let mut fingerprint = [0; 20];
    (fingerprint[0], fingerprint[9], fingerprint[10], fingerprint[19]) = (0x3f, 0x6a, 0xc4, 0x39);
    let shown = ServerCertificate { name: "PLC".into(), made_by: None, valid_to: None, fingerprint, sha256: [0; 32] };
    assert_eq!(shown.fingerprint_lines(), ["3F:00:00:00:00:00:00:00:00:6A", "C4:00:00:00:00:00:00:00:00:39"]);
}

fn until(what: impl Fn() -> bool) {
    for _ in 0..5000 {
        if what() {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("it did not come");
}

/// A wrong password sent again and again locks an account.
#[test]
fn what_a_person_has_to_settle_is_asked_once() {
    let time = FakeTime::new();
    let plc = FakePlc::new(&time);
    plc.add("G.on", Value::Bool(false));
    plc.fail_connecting(Some(Trouble::LoginRefused));
    let watch = Watch::start(Box::new(plc.clone()), AT.parse().unwrap(), Timing::default(), Box::new(time.clone())).unwrap();
    until(|| watch.latest().standing == Standing::Broken(Trouble::LoginRefused));
    plc.fail_connecting(None);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!((watch.latest().standing, plc.looked_at().len()), (Standing::Broken(Trouble::LoginRefused), 0));
    drop(watch);

    plc.fail_connecting(Some(Trouble::LoginRefused));
    let plan = || Plan::new(vec![Channel::new("G.on", ValueType::Bool)], Vec::new(), Timing::default(), Sending::Everything).unwrap();
    let to = Approved::by_person(AT.parse().unwrap(), AT).unwrap();
    let session = Session::start(Box::new(plc.clone()), to, plan(), Box::new(time.clone())).unwrap();
    until(|| session.latest().standing == Standing::Broken(Trouble::LoginRefused));
    plc.fail_connecting(None);
    std::thread::sleep(Duration::from_millis(50));
    assert!(plc.connected_to().is_empty());
    // Going live anew tries again.
    session.pause();
    session.resume(plan());
    until(|| plc.connected_to().len() == 1);
    session.end(Duration::from_secs(1));
    assert_eq!(session.ending().wait(Duration::from_secs(5)), Some(End::PutBack));
}

#[test]
fn a_variable_that_can_only_be_read_is_read_and_not_written() {
    let time = FakeTime::new();
    let plc = FakePlc::new(&time);
    plc.add("G.pump", Value::Bool(true));
    plc.lock("G.pump");
    let pump = || vec![Channel::new("G.pump", ValueType::Bool)];
    let plan = Plan::new(pump(), pump(), Timing::default(), Sending::Everything).unwrap();
    let to = Approved::by_person(AT.parse().unwrap(), AT).unwrap();
    let session = Session::start(Box::new(plc.clone()), to, plan, Box::new(time.clone())).unwrap();
    assert!(time.step());
    assert_eq!(session.latest().left_out, [LeftOut { name: "G.pump".into(), direction: Direction::Write, why: Why::ReadOnly }]);
    assert_eq!(session.latest().values.len(), 1);
}
