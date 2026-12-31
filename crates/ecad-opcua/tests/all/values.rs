//! The names of a server, and reading and writing by them.

use ecad_plc_link::plc::{Assignment, Channel, PlcDriver, Trouble, VariableKind};
use ecad_plc_link::value::{Value, ValueType};

use super::server::{Plc, Set, approved, open};

const IO: &str = "PLC_1.GVL_IO.";

fn channel(name: &str, kind: ValueType) -> Channel {
    Channel::new(format!("{IO}{name}"), kind)
}

fn given(name: &str, value: Value) -> Assignment {
    Assignment::new(format!("{IO}{name}"), value)
}

#[test]
fn the_variables_have_the_names_of_the_way_to_them_and_the_same_each_time() {
    let plc = Plc::new();
    let _server = plc.start(Set::default());
    let mut reader = open().look(plc.at()).unwrap();
    let names = reader.names().unwrap();
    let kind = |name: &str| names.iter().find(|v| v.name == name).map(|v| (v.kind.clone(), v.read_only));
    let usable = |kind, read_only| Some((VariableKind::Usable(kind), read_only));
    let not = |of: &str, read_only| Some((VariableKind::NotUsable(of.into()), read_only));
    let io = |name: &str| kind(&format!("{IO}{name}"));
    assert_eq!(io("bStart"), usable(ValueType::Bool, false));
    assert_eq!(io("rTemp"), usable(ValueType::Real, false));
    assert_eq!(io("wStatus"), usable(ValueType::Uint, false), "a type of the server's own, made from UInt16");
    assert_eq!(io("aRaw[3]"), usable(ValueType::Int, false));
    assert_eq!((io("aRaw"), io("aRaw[4]")), (None, None));
    assert_eq!(io("stMotor.bRun"), usable(ValueType::Bool, false));
    assert_eq!(io("stMotor"), None, "its members are listed");
    assert_eq!(io("bPump"), usable(ValueType::Bool, true));
    assert_eq!(kind("PLC_1.GVL_Const.MAX"), usable(ValueType::Int, true));
    assert!(matches!(io("sName"), Some((VariableKind::NotUsable(_), _))));
    assert_eq!(io("aEndless"), not("ARRAY OF INT", false));
    assert_eq!(io("aRows"), not("ARRAY OF INT", false));
    let twice: Vec<_> = names.iter().filter(|v| v.name.eq_ignore_ascii_case(&format!("{IO}twice"))).collect();
    assert!(matches!(&twice[..], [one] if one.kind == VariableKind::NotUsable("two variables of one name".into())), "{twice:?}");
    // There is a second and longer way to all of them, and one that goes in a circle.
    assert!(names.iter().all(|v| !v.name.contains("PRG_Main")), "{names:?}");
    for _ in 0..3 {
        assert_eq!(open().look(plc.at()).unwrap().names().unwrap(), names);
    }
}

#[test]
fn values_go_both_ways_with_their_types() {
    let plc = Plc::new();
    let server = plc.start(Set::default());
    let mut link = open().connect(&approved(plc.port)).unwrap();
    assert_eq!(link.read(&[channel("bStart", ValueType::Bool)]), Err(Trouble::NoSuchName(format!("{IO}bStart"))), "the names come first");
    link.names().unwrap();
    let all = [
        given("bStart", Value::Bool(true)),
        given("iLevel", Value::Int(50)),
        given("rTemp", Value::Real(3.5)),
        given("wStatus", Value::Uint(6)),
        given("aRaw[2]", Value::Int(99)),
        given("stMotor.bRun", Value::Bool(false)),
    ];
    link.write(&all).unwrap();
    let asked: Vec<Channel> = all.iter().map(|given| Channel::new(given.name.clone(), given.value.kind())).collect();
    assert_eq!(link.read(&asked).unwrap(), all.each_ref().map(|given| given.value));
    let array = [0, 1, 2, 3].map(|at| channel(&format!("aRaw[{at}]"), ValueType::Int));
    assert_eq!(link.read(&array).unwrap(), [10, 11, 99, 13].map(Value::Int), "its neighbours stay");

    let wrong = |name: &str, wanted, found: &str| Err(Trouble::WrongType { name: format!("{IO}{name}"), wanted, found: found.into() });
    assert_eq!(link.write(&[given("iLevel", Value::Real(1.0))]), wrong("iLevel", ValueType::Real, "INT"));
    assert_eq!(link.write(&[given("sName", Value::Bool(true))]), Err(Trouble::NoSuchName(format!("{IO}sName"))));
    // What the server itself does not take is said with the name.
    let refused = |done: Result<(), Trouble>, name: &str| matches!(done, Err(Trouble::Refused { name: of, .. }) if of == format!("{IO}{name}"));
    assert!(refused(link.write(&[given("iLimited", Value::Int(500))]), "iLimited"));
    assert!(refused(link.write(&[given("bStart", Value::Bool(false)), given("bPump", Value::Bool(false))]), "bPump"));
    assert_eq!(link.read(&[channel("iLevel", ValueType::Int)]).unwrap(), [Value::Int(50)]);
    server.hide("GVL_IO.rTemp");
    assert!(refused(link.read(&[channel("rTemp", ValueType::Real)]).map(drop), "rTemp"));
    server.remove("GVL_IO.wStatus");
    assert_eq!(link.read(&[channel("wStatus", ValueType::Uint)]), Err(Trouble::NoSuchName(format!("{IO}wStatus"))));
}

#[test]
fn a_server_that_takes_few_at_once_is_asked_in_parts() {
    let plc = Plc::new();
    let _server = plc.start(Set { most: 2, ..Set::default() });
    let mut link = open().connect(&approved(plc.port)).unwrap();
    link.names().unwrap();
    let values: Vec<Assignment> =
        (0..4).map(|at| given(&format!("aRaw[{at}]"), Value::Int(at))).chain([given("bStart", Value::Bool(true))]).collect();
    link.write(&values).unwrap();
    let asked: Vec<Channel> = values.iter().map(|given| Channel::new(given.name.clone(), given.value.kind())).collect();
    assert_eq!(link.read(&asked).unwrap(), values.iter().map(|given| given.value).collect::<Vec<_>>());
}
