//! A server that stops, begins anew, says nothing or talks nonsense: each is a trouble in bounded time, and nothing is tried again by the library.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use ecad_opcua::{Keeper, OpcUaDriver, STANDS_STILL};
use ecad_plc_link::access::{Access, Login, Security};
use ecad_plc_link::plan::{Plan, Sending, Timing};
use ecad_plc_link::plc::{Assignment, Channel, PlcDriver, PlcState, Trouble};
use ecad_plc_link::session::{End, Session, Standing};
use ecad_plc_link::time::Time;
use ecad_plc_link::value::{Value, ValueType};
use opcua::types::ServerState;

use super::server::{Door, Kept, Plc, Set, approved, at, nonsense, open};

const START: &str = "PLC_1.GVL_IO.bStart";

fn start() -> [Channel; 1] {
    [Channel::new(START, ValueType::Bool)]
}

#[test]
fn a_server_that_is_gone_is_a_lost_link_and_the_library_does_not_come_back() {
    let plc = Plc::new();
    let server = plc.start(Set::default());
    let (door, port) = Door::to(plc.port);
    let mut reader = open().look(at(port)).unwrap();
    reader.names().unwrap();
    let was = reader.program().unwrap();
    server.stop();
    drop(server);
    let since = Instant::now();
    while reader.read(&start()).is_ok() {
        assert!(since.elapsed() < Duration::from_secs(5));
    }
    assert_eq!(reader.read(&start()), Err(Trouble::GoneAway));
    let came = door.came.load(SeqCst);

    let _server = plc.start(Set::default());
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!((door.came.load(SeqCst), reader.read(&start())), (came, Err(Trouble::GoneAway)));
    let mut anew = open().look(at(port)).unwrap();
    anew.names().unwrap();
    assert!(anew.read(&start()).is_ok() && anew.program().unwrap() != was);
}

#[test]
#[ignore = "slow: a request is given 2 s"]
fn a_server_that_says_nothing_is_given_up_in_time() {
    let plc = Plc::new();
    let _server = plc.start(Set::default());
    let (door, port) = Door::to(plc.port);
    let mut reader = open().look(at(port)).unwrap();
    reader.names().unwrap();
    door.is_shut.store(true, SeqCst);
    let since = Instant::now();
    assert_eq!(reader.read(&start()), Err(Trouble::GoneAway));
    drop(reader);
    assert!(since.elapsed() < Duration::from_secs(5), "{:?}", since.elapsed());
    door.is_shut.store(false, SeqCst);
}

#[test]
#[ignore = "slow: a silent server is given 5 s to answer"]
fn a_silent_server_does_not_hold_up_connecting() {
    assert!(matches!(open().look(Plc::new().at()).err(), Some(Trouble::NoRoute(_))), "nothing is there");
    let since = Instant::now();
    let trouble = open().look(at(nonsense(Vec::new()))).err();
    assert!(matches!(trouble, Some(Trouble::NoRoute(_) | Trouble::GoneAway)), "{trouble:?}");
    assert!(since.elapsed() < Duration::from_secs(8), "{:?}", since.elapsed());
}

#[test]
fn nonsense_is_a_trouble_and_no_crash() {
    let word = |of: u32| of.to_le_bytes();
    let hello = [&b"ACKF"[..], &word(28), &word(0), &word(65536), &word(65536), &word(0), &word(0)].concat();
    let answers = [
        b"HTTP/1.1 400 Bad Request\r\n\r\n".to_vec(),
        vec![0; 64],
        vec![0xff; 4096],
        [&b"ACKF"[..], &word(28), &[0; 20]].concat(),
        [&b"ACKF"[..], &word(u32::MAX), &[0xff; 20]].concat(),
        [&hello[..], b"OPNF", &word(60), &[0x41; 52]].concat(),
        [&hello[..], b"MSGF", &word(9), &[0]].concat(),
        [&b"ERRF"[..], &word(16), &word(0x8001_0000), &word(u32::MAX)].concat(),
    ];
    let tries = answers.map(|answer| {
        std::thread::spawn(move || {
            let since = Instant::now();
            (open().look(at(nonsense(answer))).err(), since.elapsed())
        })
    });
    for (which, one) in tries.into_iter().enumerate() {
        let (trouble, took) = one.join().unwrap();
        assert!(matches!(trouble, Some(Trouble::NoRoute(_) | Trouble::GoneAway | Trouble::NotUnderstood(_))), "{which}: {trouble:?}");
        assert!(took < Duration::from_secs(8), "{which}: {took:?}");
    }
}

#[test]
fn a_server_that_is_paused_or_empty_is_told_apart() {
    let plc = Plc::new();
    let server = plc.start(Set::default());
    let mut reader = open().look(plc.at()).unwrap();
    for (state, is) in [
        (ServerState::Suspended, PlcState::Stopped),
        (ServerState::NoConfiguration, PlcState::NoProgram),
        (ServerState::Failed, PlcState::Other(1)),
        (ServerState::Running, PlcState::Running),
    ] {
        server.is_in(state);
        assert_eq!(reader.state(), Ok(is));
    }
}

/// The namespace of the program has another number after the restart.
#[test]
#[ignore = "slow: a variable has to stand still for 3 s"]
fn a_program_that_stands_still_is_found_so_at_once_when_it_is_connected_to_again() {
    let plc = Plc::new();
    let server = plc.start(Set::default());
    let access = Access::new(Security::Open, Login::Nobody, Some("PLC_1.GVL_IO.nCycles".into())).unwrap();
    let kept: Arc<dyn Keeper> = Arc::new(Kept::default());
    let mut driver = OpcUaDriver::new(access, kept);
    let mut reader = driver.look(plc.at()).unwrap();
    reader.names().unwrap();
    for cycle in 2..8u32 {
        server.set("GVL_IO.nCycles", cycle);
        assert_eq!(reader.state(), Ok(PlcState::Running));
        std::thread::sleep(STANDS_STILL / 5);
    }
    std::thread::sleep(STANDS_STILL);
    assert_eq!(reader.state(), Ok(PlcState::Stopped));
    drop((reader, server));

    let server = plc.start(Set { shifted: true, ..Set::default() });
    server.set("GVL_IO.nCycles", 7u32);
    let mut reader = driver.look(plc.at()).unwrap();
    assert_eq!(reader.state(), Ok(PlcState::Stopped), "before the names are read");
    server.set("GVL_IO.nCycles", 8u32);
    assert_eq!(reader.state(), Ok(PlcState::Running));
}

struct Clock(Instant);

impl Time for Clock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

/// All of it together: the session of the link writes and reads, loses the server, finds it again, and puts back what it wrote.
#[test]
fn a_session_goes_on_by_itself_after_a_restart_and_puts_back_what_it_wrote() {
    let plc = Plc::new();
    let mut server = Some(plc.start(Set::default()));
    let each = Duration::from_millis(50);
    let timing = Timing { round: each, state: each, again: each };
    let writes = vec![Channel::new(START, ValueType::Bool), Channel::new("PLC_1.GVL_IO.bPump", ValueType::Bool)];
    let reads = vec![Channel::new("PLC_1.GVL_IO.bPump", ValueType::Bool)];
    let plan = Plan::new(writes, reads, timing, Sending::Everything).unwrap();
    let session = Session::start(Box::new(open()), approved(plc.port), plan, Box::new(Clock(Instant::now()))).unwrap();
    session.give(&[Assignment::new(START, Value::Bool(true))]).unwrap();
    let until = |what: &dyn Fn(&Standing) -> bool| {
        let since = Instant::now();
        while !what(&session.latest().standing) {
            assert!(since.elapsed() < Duration::from_secs(15), "{:?}", session.latest());
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    until(&|standing| *standing == Standing::Working);
    let latest = session.latest();
    assert_eq!((latest.left_out.len(), latest.pace), (1, None), "what can only be read is not written, and no speed is known: {latest:?}");
    assert_eq!(latest.values, [Assignment::new("PLC_1.GVL_IO.bPump", Value::Bool(true))]);
    drop(server.take());
    until(&|standing| matches!(standing, Standing::Broken(_)));
    server = Some(plc.start(Set::default()));
    until(&|standing| *standing == Standing::Working);
    let mut reader = open().look(plc.at()).unwrap();
    reader.names().unwrap();
    assert_eq!(reader.read(&start()).unwrap(), [Value::Bool(true)]);
    session.end(Duration::from_secs(5));
    assert_eq!(session.ending().wait(Duration::from_secs(10)), Some(End::PutBack));
    assert_eq!(reader.read(&start()).unwrap(), [Value::Bool(false)]);
    drop(server);
}
