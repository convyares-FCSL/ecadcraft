//! A connection against a PLC in memory that answers the requests of ADS byte by byte.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;

const PORT: u16 = 851;

#[derive(Default)]
struct Memory {
    /// Each variable: its name and its bytes. Its handle is its place plus 100.
    variables: Vec<(&'static str, Vec<u8>)>,
    states: HashMap<u16, u16>,
    /// The handles that are out.
    out: Vec<u32>,
    /// How many names each request for values had.
    writes: Vec<u32>,
    /// Changes the bytes of an answer to a request of this group.
    spoil: Option<(u32, fn(&mut Vec<u8>))>,
    restarted: bool,
}

#[derive(Clone, Default)]
struct Plc(Rc<RefCell<Memory>>);

impl Plc {
    fn with(variables: &[(&'static str, &[u8])]) -> Plc {
        let plc = Plc::default();
        plc.0.borrow_mut().variables = variables.iter().map(|(name, bytes)| (*name, bytes.to_vec())).collect();
        plc
    }

    fn connect(&self) -> Connection {
        Connection::new(Box::new(self.clone()), PORT)
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        self.0.borrow().variables.iter().find(|(own, _)| *own == name).unwrap().1.clone()
    }
}

fn at(bytes: &[u8], place: usize) -> u32 {
    number(bytes, 4 * place).unwrap()
}

impl Wire for Plc {
    fn state(&mut self, port: u16) -> Result<u16, Fault> {
        self.0.borrow().states.get(&port).copied().ok_or(Fault::NoPort)
    }

    fn read(&mut self, _: u16, asked: u32, _: u32, length: u32) -> Result<Vec<u8>, Fault> {
        let mut answer = vec![0; length as usize];
        if asked == group::LIST_SIZES {
            answer[4..8].copy_from_slice(&40_u32.to_le_bytes());
        }
        if let Some((_, spoil)) = self.0.borrow().spoil.filter(|(group, _)| *group == asked) {
            spoil(&mut answer);
        }
        Ok(answer)
    }

    fn read_write(&mut self, port: u16, asked: u32, count: u32, length: u32, sent: &[u8]) -> Result<Vec<u8>, Fault> {
        assert_eq!(port, PORT);
        let mut plc = self.0.borrow_mut();
        let count = count as usize;
        let (mut errors, mut bytes) = (Vec::new(), Vec::new());
        match asked {
            group::MANY_READ_WRITE => {
                let mut texts = &sent[16 * count..];
                for part in sent.chunks(16).take(count) {
                    let (own, rest) = texts.split_at(at(part, 3) as usize);
                    texts = rest;
                    let found = plc.variables.iter().position(|(name, _)| name.bytes().chain([0]).eq(own.iter().copied()));
                    let answer = match (found, at(part, 0)) {
                        (None, _) => Err(0x710_u32),
                        (Some(place), group::HANDLE_BY_NAME) => {
                            plc.out.push(100 + place as u32);
                            Ok(vec![100 + place as u32])
                        }
                        (Some(place), group::PLACE_BY_NAME) => Ok(vec![0x4040, 0, plc.variables[place].1.len() as u32]),
                        (Some(_), other) => panic!("group {other:X}"),
                    };
                    let (error, answer) = answer.map_or_else(|error| (error, Vec::new()), |answer| (0, answer));
                    errors.extend([error, 4 * answer.len() as u32].iter().flat_map(|number| number.to_le_bytes()));
                    bytes.extend(answer.iter().flat_map(|number| number.to_le_bytes()));
                }
            }
            group::MANY_READ => {
                for part in sent.chunks(12).take(count) {
                    let value = plc.variables[at(part, 1) as usize - 100].1.clone();
                    assert_eq!((at(part, 0), at(part, 2) as usize), (group::VALUE_BY_HANDLE, value.len()));
                    errors.extend(if plc.restarted { 0x711_u32 } else { 0 }.to_le_bytes());
                    bytes.extend(value);
                }
            }
            group::MANY_WRITE => {
                let mut values = &sent[12 * count..];
                let mut writes = 0;
                for part in sent.chunks(12).take(count) {
                    let (own, rest) = values.split_at(at(part, 2) as usize);
                    values = rest;
                    match at(part, 0) {
                        group::RELEASE_HANDLE => plc.out.retain(|handle| *handle != at(own, 0)),
                        group::VALUE_BY_HANDLE => {
                            plc.variables[at(part, 1) as usize - 100].1 = own.to_vec();
                            writes += 1;
                        }
                        other => panic!("group {other:X}"),
                    }
                    errors.extend(0_u32.to_le_bytes());
                }
                assert!(values.is_empty());
                plc.writes.push(writes);
            }
            other => panic!("group {other:X}"),
        }
        errors.extend(bytes);
        assert!(errors.len() <= length as usize, "more than was asked for");
        if let Some((_, spoil)) = plc.spoil.filter(|(group, _)| *group == asked) {
            spoil(&mut errors);
        }
        Ok(errors)
    }
}

#[test]
fn values_go_and_come_by_name_and_the_handles_are_given_back() {
    let plc = Plc::with(&[("G.a", &[0]), ("G.b", &[0, 0]), ("G.c", &[1, 2, 3, 4])]);
    let mut connection = plc.connect();
    connection.write(&[("G.b", &[7, 8]), ("G.a", &[1])]).unwrap();
    assert_eq!(connection.read(&[("G.c", 4), ("G.a", 1), ("G.b", 2), ("G.a", 1)]).unwrap(), [vec![1, 2, 3, 4], vec![1], vec![7, 8], vec![1]]);
    assert_eq!(plc.0.borrow().out.len(), 3, "one handle for a name");
    drop(connection);
    assert!(plc.0.borrow().out.is_empty());
}

#[test]
fn a_value_of_another_size_or_an_unknown_name_is_refused_before_anything_is_written() {
    let plc = Plc::with(&[("G.a", &[0]), ("G.b", &[0, 0])]);
    let mut connection = plc.connect();
    let short = connection.write(&[("G.a", &[1]), ("G.b", &[7])]);
    assert_eq!(short, Err(Fault::OtherSize { name: "G.b".to_owned(), asked: 1, has: 2 }));
    for name in ["G.gone", "G.a\0", "G.\u{4e00}"] {
        assert_eq!(connection.write(&[("G.a", &[1]), (name, &[1])]), Err(Fault::NoSuchName(name.to_owned())));
    }
    assert_eq!(connection.read(&[("G.b", 4)]), Err(Fault::OtherSize { name: "G.b".to_owned(), asked: 4, has: 2 }));
    assert_eq!(plc.bytes("G.a"), [0]);
    drop(connection);
    assert!(plc.0.borrow().out.is_empty(), "also the handles of requests that failed");
}

#[test]
fn many_names_go_in_requests_of_a_bounded_size() {
    let names: Vec<&'static str> = (0..AT_ONCE + 1).map(|at| &*format!("G.x{at}").leak()).collect();
    let plc = Plc::with(&names.iter().map(|name| (*name, &[0_u8][..])).collect::<Vec<_>>());
    let mut connection = plc.connect();
    connection.write(&names.iter().map(|name| (*name, &[1_u8][..])).collect::<Vec<_>>()).unwrap();
    let values = connection.read(&names.iter().map(|name| (*name, 1)).collect::<Vec<_>>()).unwrap();
    assert!(values.len() == names.len() && values.iter().all(|value| value == &[1]));
    assert_eq!(plc.0.borrow().writes, [AT_ONCE as u32, 1]);
}

#[test]
fn an_answer_that_is_too_short_or_too_long_is_not_used() {
    let spoils: [fn(&mut Vec<u8>); 3] = [|answer| answer.clear(), |answer| answer.truncate(answer.len().saturating_sub(1)), |answer| answer.push(0)];
    for (at, spoil) in spoils.into_iter().enumerate() {
        for group in [group::MANY_READ, group::MANY_WRITE, group::MANY_READ_WRITE, group::SYMBOLS] {
            // Bytes after the last of the answers for handles do no harm: each says how long it is.
            if group == group::MANY_READ_WRITE && at == 2 {
                continue;
            }
            let plc = Plc::with(&[("G.a", &[0])]);
            plc.0.borrow_mut().spoil = Some((group, spoil));
            let mut connection = plc.connect();
            let fault = match group {
                group::MANY_WRITE => connection.write(&[("G.a", &[1])]).unwrap_err(),
                group::SYMBOLS => connection.variables().unwrap_err(),
                _ => connection.read(&[("G.a", 1)]).unwrap_err(),
            };
            assert!(matches!(fault, Fault::NotUnderstood(_)), "{group:X} {at}: {fault}");
        }
    }
    // A length inside the answer that reaches past its end.
    assert_eq!(apart(&[0, 0, 0, 0, 255, 255, 255, 255, 1], 1), None);
}

#[test]
fn a_restart_and_the_numbers_of_errors_are_told_apart() {
    let plc = Plc::with(&[("G.a", &[0])]);
    let mut connection = plc.connect();
    connection.read(&[("G.a", 1)]).unwrap();
    plc.0.borrow_mut().restarted = true;
    assert_eq!(connection.read(&[("G.a", 1)]), Err(Fault::Restarted));
    assert_eq!(Fault::from_number(0x745, None), Fault::TimedOut);
    assert_eq!(Fault::from_number(0x705, Some("G.a")).to_string(), "ADS error 0x705 for G.a");
}

#[test]
fn the_state_of_a_program_or_of_the_system_when_there_is_none() {
    for (states, expected) in [
        (&[(PORT, 5)][..], State::Run),
        (&[(PORT, 6)], State::Stop),
        (&[(PORT, 0), (SYSTEM_PORT, 5)], State::Run),
        (&[(SYSTEM_PORT, 15)], State::Config),
        (&[(SYSTEM_PORT, 5)], State::NoProgram),
        (&[], State::NoProgram),
        (&[(PORT, 3)], State::Other(3)),
    ] {
        let plc = Plc::default();
        plc.0.borrow_mut().states = states.iter().copied().collect();
        assert_eq!(plc.connect().state(), Ok(expected), "{states:?}");
    }
}

#[test]
fn another_list_of_names_has_another_version() {
    let plc = Plc::with(&[]);
    let mut connection = plc.connect();
    let first = connection.version().unwrap();
    assert_eq!(connection.version().unwrap(), first);
    // The PLC counts its lists, and one that does not has another size.
    for group in [group::VERSION, group::LIST_SIZES] {
        plc.0.borrow_mut().spoil = Some((group, |answer| answer[0] = 9));
        assert_ne!(connection.version().unwrap(), first);
    }
}
