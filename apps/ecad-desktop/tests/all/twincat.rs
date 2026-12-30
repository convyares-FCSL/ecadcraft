//! The way to a TwinCAT PLC.
//!
//! [`a_real_program_is_worked_by_name`] needs a TwinCAT and a program made for it, running at port 851. It has a list of global variables
//! `GVL_IO`: a motor `doMotor` that `diStart` starts and `diStop` (on while the button is not pressed) holds, `doDelayed` a while after it,
//! `aiLevelRaw` (0 to 32767) shown in percent as `aoLevelPct`, the number of `diSpare` that are on in `aoCount[0]`, the cycles of the program in `aoCount[1]`, and
//! `stPumpIn.iSpeedRaw` in percent as `stPumpOut.rSpeedPct`.

use std::time::{Duration, Instant};

use ecad_desktop::twincat::TwinCatDriver;
use ecad_plc_link::address::Approved;
use ecad_plc_link::plan::{Plan, Sending, Timing};
use ecad_plc_link::plc::{Assignment, Channel, PlcDriver, PlcState, Trouble, VariableKind};
use ecad_plc_link::session::{Session, Standing};
use ecad_plc_link::time::Time;
use ecad_plc_link::value::{Value, ValueType};

/// Names the one PLC the test may write to, by its AMS NetId.
const ALLOWED: &str = "ECAD_TEST_PLC";

struct Clock(Instant);

impl Time for Clock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

#[cfg(not(windows))]
#[test]
fn without_twincat_connecting_says_so() {
    let text = "10.0.0.1.1.1:851";
    let approved = Approved::by_person(text.parse().unwrap(), text).unwrap();
    let trouble = TwinCatDriver::default().connect(&approved).err();
    assert!(matches!(trouble, Some(Trouble::NotInstalled { .. })), "{trouble:?}");
}

/// Waits until a name has a value the test accepts.
fn expect(session: &Session, name: &str, wanted: impl Fn(Value) -> bool) {
    let started = Instant::now();
    loop {
        let latest = session.latest();
        let value = latest.values.iter().find(|given| given.name == name).map(|given| given.value);
        if latest.standing == Standing::Working && value.is_some_and(&wanted) {
            println!("{name} = {value:?} after {:?}, a round took {:?}", started.elapsed(), latest.took);
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "{name} is {value:?}, {:?}, left out {:?}", latest.standing, latest.left_out);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "needs a TwinCAT that runs the program described above, named in ECAD_TEST_PLC"]
fn a_real_program_is_worked_by_name() {
    use ValueType::{Bool, Int, Real};
    // Every ignored test also runs before a release, where there is no PLC: it does nothing then, as a test for a child process does.
    let Ok(net_id) = std::env::var(ALLOWED) else {
        eprintln!("NOT RUN: {ALLOWED} names no PLC, and this test talks to no other");
        return;
    };
    let text = format!("{net_id}:851");
    let approved = Approved::by_person(text.parse().unwrap(), &text).unwrap();
    let channels = |list: &[(&str, ValueType)]| list.iter().map(|(name, kind)| Channel::new(*name, *kind)).collect::<Vec<_>>();
    let writes = channels(&[
        ("GVL_IO.diStart", Bool),
        ("GVL_IO.diStop", Bool),
        ("GVL_IO.aiLevelRaw", Int),
        ("GVL_IO.diSpare[3]", Bool),
        ("GVL_IO.stPumpIn.iSpeedRaw", Int),
    ]);
    let reads = channels(&[
        ("GVL_IO.doMotor", Bool),
        ("GVL_IO.doDelayed", Bool),
        ("GVL_IO.aoLevelPct", Real),
        ("GVL_IO.aoCount[0]", Int),
        ("GVL_IO.aoCount[1]", Int),
        ("GVL_IO.stPumpOut.rSpeedPct", Real),
    ]);

    // Nothing is written before the program is known to be the one described.
    let mut plc = TwinCatDriver::default().connect(&approved).unwrap();
    assert_eq!(plc.state(), Ok(PlcState::Running));
    let asked = Instant::now();
    let names = plc.names().unwrap();
    println!("{} names in {:?}", names.len(), asked.elapsed());
    for channel in writes.iter().chain(&reads) {
        let found = names.iter().find(|variable| variable.name.eq_ignore_ascii_case(&channel.name));
        assert_eq!(found.map(|variable| &variable.kind), Some(&VariableKind::Usable(channel.kind)), "{}", channel.name);
    }
    assert_eq!(plc.read(&[Channel::new("GVL_IO.none", Bool)]), Err(Trouble::NoSuchName("GVL_IO.none".to_owned())));
    assert!(matches!(plc.write(&[Assignment::new(names_as(&names, "GVL_IO.aiLevelRaw"), Value::Dint(1))]), Err(Trouble::WrongType { .. })));
    drop(plc);

    let plan = Plan::new(writes, reads, Timing::default(), Sending::Changes).unwrap();
    let session = Session::start(Box::new(TwinCatDriver::default()), approved, plan, Box::new(Clock(Instant::now()))).unwrap();
    let give = |name: &str, value: Value| session.give(&[Assignment::new(name, value)]).unwrap();
    let near = |wanted: f32| move |value| matches!(value, Value::Real(found) if (found - wanted).abs() < 0.01);
    // Every input off, and every output seen to follow, so that nothing below is left over from an earlier run.
    let rest = || {
        let off = [
            ("GVL_IO.diStart", Value::Bool(false)),
            ("GVL_IO.diStop", Value::Bool(false)),
            ("GVL_IO.aiLevelRaw", Value::Int(0)),
            ("GVL_IO.diSpare[3]", Value::Bool(false)),
            ("GVL_IO.stPumpIn.iSpeedRaw", Value::Int(0)),
        ];
        session.give(&off.map(|(name, value)| Assignment::new(name, value))).unwrap();
        for name in ["GVL_IO.doMotor", "GVL_IO.doDelayed"] {
            expect(&session, name, |value| value == Value::Bool(false));
        }
        for name in ["GVL_IO.aoLevelPct", "GVL_IO.stPumpOut.rSpeedPct"] {
            expect(&session, name, near(0.0));
        }
        expect(&session, "GVL_IO.aoCount[0]", |value| value == Value::Int(0));
    };
    rest();
    give("GVL_IO.diStop", Value::Bool(true));
    give("GVL_IO.diStart", Value::Bool(true));
    expect(&session, "GVL_IO.doMotor", |value| value == Value::Bool(true));
    give("GVL_IO.diStart", Value::Bool(false));
    expect(&session, "GVL_IO.doDelayed", |value| value == Value::Bool(true));
    // Long after the button was let go.
    std::thread::sleep(Duration::from_secs(1));
    expect(&session, "GVL_IO.doMotor", |value| value == Value::Bool(true));
    give("GVL_IO.aiLevelRaw", Value::Int(16384));
    expect(&session, "GVL_IO.aoLevelPct", near(50.0015));
    give("GVL_IO.diSpare[3]", Value::Bool(true));
    expect(&session, "GVL_IO.aoCount[0]", |value| value == Value::Int(1));
    give("GVL_IO.stPumpIn.iSpeedRaw", Value::Int(32767));
    expect(&session, "GVL_IO.stPumpOut.rSpeedPct", near(100.0));

    rest();
    let cycles = || {
        let latest = session.latest();
        let count = latest.values.iter().find(|given| given.name == "GVL_IO.aoCount[1]").map(|given| given.value);
        let Some(Value::Int(count)) = count else { panic!("no count of cycles: {count:?}") };
        (count, Instant::now())
    };
    let before = cycles();
    let (mut seen, mut times) = (session.latest().rounds, Vec::new());
    while times.len() < 100 {
        let latest = session.latest();
        assert_eq!(latest.standing, Standing::Working);
        if latest.rounds != seen {
            seen = latest.rounds;
            times.extend(latest.took);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let after = cycles();
    let counted = f64::from(after.0.wrapping_sub(before.0));
    println!("the program ran {:.0} cycles a second", counted / after.1.duration_since(before.1).as_secs_f64());
    times.sort();
    println!("{} rounds that read: median {:?}, worst {:?}", times.len(), times[times.len() / 2], times[times.len() - 1]);
    let asked = Instant::now();
    session.stop();
    while !session.is_over() {
        assert!(asked.elapsed() < Duration::from_secs(20), "the session did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("ended {:?} after it was told to", asked.elapsed());
}

/// The name as the PLC spells it.
fn names_as(names: &[ecad_plc_link::plc::Variable], name: &str) -> String {
    names.iter().find(|variable| variable.name.eq_ignore_ascii_case(name)).map(|variable| variable.name.clone()).unwrap()
}
