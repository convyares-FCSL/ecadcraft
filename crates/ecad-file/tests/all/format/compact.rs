//! The compact form: every value reads back the same, names and sessions are written once, and damaged or hostile bytes are
//! refused without a panic.

use std::collections::BTreeMap;

use ecad_file::compact::{self, Names, NewName, kind};
use ecad_model::{DeviceId, IdAllocator};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::common::*;

fn bytes(v: &impl Serialize) -> Vec<u8> {
    compact::write(v, &mut Names::default(), 1).unwrap()
}

/// `v` written and read with nothing known before.
fn round(v: &Value) -> Value {
    compact::read(&bytes(v), &Names::default()).unwrap()
}

#[test]
fn every_kind_of_value_reads_back_the_same() {
    let id = IdAllocator::seeded(3).fresh::<DeviceId>().hex();
    let all = json!({
        "nothing": null, "yes": true, "no": false, "": "", "text": "Größe ½ \"x\"\n", "long name of more than sixty bytes, which is written out where it stands": 1,
        "whole": [0, 1, 14, 15, 16, 142, 143, 4_294_967_296_u64, u64::MAX, -1, -15, -16, -17, i64::MIN],
        "id": [id, "0000000000000000000000000000002a", "0000000000000000000000000000002A", "ffffffffffffffffffffffffffffffff"],
        "list": [[], {}, [[]], {"a": {"a": {"a": []}}}],
    });
    assert_eq!(round(&all), all);
}

/// The example in `docs/reference/file-format.md`, "The compact form".
#[test]
fn the_example_of_the_format_page_reads_as_it_says() {
    let page = include_str!("../../../../../docs/reference/file-format.md");
    let example = page.split("For example, read with no names").nth(1).unwrap();
    let hex: String = example.split("```").nth(1).unwrap().split_whitespace().collect();
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    let said: Value = serde_json::from_str(example.split("are `").nth(1).unwrap().split('`').next().unwrap()).unwrap();
    assert_eq!(compact::read::<Value>(&bytes, &Names::default()).unwrap(), said);
    assert!(example.starts_with(&format!(" known before, these {} bytes", bytes.len())), "{}", bytes.len());
}

#[test]
fn every_number_reads_back_as_the_same_number() {
    let mut numbers = vec![0.0, -0.0, 0.1, -0.1, 0.001, 12.5, -2.54, 25.4, 1.0 / 3.0, 1e21, 1e-7, 0.0005, 9e15, 1e300, f64::MIN_POSITIVE, f64::MAX];
    numbers.extend((0..2_000).map(|i| f64::from(i) * 0.127 - 100.0));
    for v in numbers {
        let back: f64 = compact::read(&bytes(&v), &Names::default()).unwrap();
        assert_eq!(back.to_bits(), v.to_bits(), "{v}");
    }
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(compact::write(&v, &mut Names::default(), 1).is_err(), "{v} has no form");
    }
    assert_eq!((bytes(&2.5).len(), bytes(&25.0).len(), bytes(&3.0).len()), (3, 2, 1), "what a drawing has most of is short");
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Word {
    Alone,
    One(f64),
    Two(u8, String),
    Fields { a: Option<bool>, b: () },
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
enum Tagged {
    Ways { marks: Vec<u8> },
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Shapes {
    words: Vec<Word>,
    tagged: Tagged,
    ways: BTreeMap<u8, char>,
    ids: BTreeMap<DeviceId, Option<DeviceId>>,
    tuple: (i8, u64, f32),
}

#[test]
fn types_of_every_shape_read_back_and_say_the_same_as_their_json() {
    let mut ids = IdAllocator::seeded(9);
    let all = Shapes {
        words: vec![Word::Alone, Word::One(0.5), Word::Two(7, "x".into()), Word::Fields { a: Some(true), b: () }, Word::Fields { a: None, b: () }],
        tagged: Tagged::Ways { marks: vec![1, 2] },
        ways: BTreeMap::from([(1, 'a'), (12, 'ß')]),
        ids: (0..20).map(|i| (ids.fresh(), (i % 2 == 0).then(|| ids.fresh()))).collect(),
        tuple: (-3, u64::MAX, 0.25),
    };
    let b = bytes(&all);
    assert_eq!(compact::read::<Shapes>(&b, &Names::default()).unwrap(), all);
    assert_eq!(compact::read::<Value>(&b, &Names::default()).unwrap(), serde_json::to_value(&all).unwrap());
}

#[test]
fn a_name_and_a_session_are_written_once_and_a_later_value_needs_them() {
    let mut ids = IdAllocator::seeded(11);
    let mut names = Names::default();
    // The first ID of a session is written whole; the second starts the session.
    let alone = json!([ids.fresh::<DeviceId>().hex()]);
    let b = compact::write(&alone, &mut names, 1).unwrap();
    assert_eq!((b.len(), names.is_empty()), (18, true));
    assert_eq!(compact::read::<Value>(&b, &names).unwrap(), alone);
    let one = json!({"device": ids.fresh::<DeviceId>().hex()});
    let two = json!({"device": ids.fresh::<DeviceId>().hex(), "layer": 1});
    let first = compact::write(&one, &mut names, 1).unwrap();
    let after_first = names.clone();
    let second = compact::write(&two, &mut names, 2).unwrap();
    assert!(second.len() < first.len(), "{} {}", second.len(), first.len());
    assert_eq!(compact::carried(&first).unwrap(), [(0, NewName::Name("device".into())), (0, NewName::Session(11))]);
    assert_eq!(compact::carried(&second).unwrap(), [(1, NewName::Name("layer".into()))]);
    // Read with all the names there are, or with those of the steps before.
    for known in [&names, &after_first] {
        assert_eq!(compact::read::<Value>(&second, known).unwrap(), two);
    }
    assert_eq!(compact::read::<Value>(&first, &names).unwrap(), one);
    // Made again from what the values carry, and cut back to a step.
    let mut again = Names::default();
    again.take_in(compact::carried(&first).unwrap(), 1).unwrap();
    assert_eq!(again, after_first);
    again.take_in(compact::carried(&second).unwrap(), 2).unwrap();
    assert_eq!(again, names);
    assert_eq!(again.at(1), after_first);
    // Not known, or known as another name.
    assert!(compact::read::<Value>(&second, &Names::default()).is_err());
    let mut other = Names::default();
    compact::write(&json!({"wire": 1, "cable": 2}), &mut other, 1).unwrap();
    assert!(compact::read::<Value>(&first, &other).is_err());
}

/// A library's step says its words itself: the names that later steps go on from stay few, and it reads back the same.
#[test]
fn a_library_gives_the_names_of_later_steps_nothing() {
    let rows: BTreeMap<String, String> = (0..300).map(|n| (format!("key.{n}"), "x".to_string())).collect();
    let mut names = Names::default();
    let b = compact::write(&json!({"known": 1}), &mut names, 1).unwrap();
    assert!(!b.is_empty() && names.len().0 == 1);
    let once = compact::write(&(compact::Once(&json!({"known": rows})), json!({"later": 1})), &mut names, 2).unwrap();
    let texts: Vec<&str> = names.texts().map(|(t, _)| t).collect();
    assert_eq!(texts, ["known", "later"], "a name in it that is known is its number, and after it names are numbered again");
    assert_eq!(compact::read::<Value>(&once, &names).unwrap(), json!([{"known": rows}, {"later": 1}]));

    let f = fixture();
    let mut names = Names::default();
    let (mut libraries, mut others) = (0, 0);
    for tx in f.ledger.log() {
        let before = names.len().0;
        let b = ecad_file::record::bytes(tx, &mut names).unwrap();
        let same = |v: &Value| ecad_file::canonical::canonical(v).unwrap();
        assert_eq!(same(&compact::read(&b, &names).unwrap()), same(&ecad_file::record::tx_value(tx).unwrap()));
        let of_library = tx.ops.iter().all(|op| matches!(op, ecad_model::Op::SetLibrary { .. }));
        *(if of_library { &mut libraries } else { &mut others }) += names.len().0 - before;
    }
    assert!(others > 50 && libraries < 10, "{libraries} names from steps of libraries, {others} from the others");
    assert!(names.texts().all(|(t, _)| t != "field_values"), "a word of a copy has no number");
}

#[test]
fn a_value_that_cannot_be_written_leaves_the_names_as_they_were() {
    let mut names = Names::default();
    assert!(compact::write(&BTreeMap::from([("a", 1.0), ("b", f64::NAN)]), &mut names, 1).is_err());
    assert!(names.is_empty());
}

#[test]
fn every_record_of_the_fixture_reads_back_as_its_json() {
    let f = fixture();
    let mut names = Names::default();
    for tx in f.ledger.log() {
        let json: Value = serde_json::from_slice(&ecad_file::canonical::canonical(&ecad_file::record::tx_value(tx).unwrap()).unwrap()).unwrap();
        let b = compact::write(&ecad_file::record::tx_value(tx).unwrap(), &mut names, tx.seq).unwrap();
        let back: Value = compact::read(&b, &names).unwrap();
        assert_eq!(ecad_file::canonical::canonical(&back).unwrap(), ecad_file::canonical::canonical(&json).unwrap());
    }
}

/// A snapshot of the fixture: a chunk of every kind there is, each read back as the same object and as JSON by itself.
#[test]
fn a_chunk_of_every_kind_reads_back_by_itself() {
    use ecad_file::chunks::{KINDS, META_KEY, ModelMeta, PROJECT_KEY, assemble, build_full};
    let f = fixture();
    let (set, chunks) = build_full(f.ledger.document(), &ModelMeta::default()).unwrap();
    let body = |h| chunks.iter().find(|c| c.hash == h).unwrap().body.clone();
    let bodies: Vec<(String, Vec<u8>)> = set.chunks.iter().map(|(k, h)| (k.clone(), body(*h))).collect();
    let has = |start: &str| {
        let found = bodies.iter().find(|(k, b)| k.starts_with(start) && b.len() > 1);
        let (key, body) = found.unwrap_or_else(|| panic!("the fixture has nothing of {start}: add one to it"));
        assert!(compact::read::<Value>(body, &Names::default()).unwrap().as_object().is_some_and(|o| !o.is_empty()), "{key}");
    };
    has("page:");
    has(PROJECT_KEY);
    assert!(set.chunks.contains_key(META_KEY));
    KINDS.iter().for_each(|kind| has(&format!("model:{kind}:")));
    let (back, _) = assemble(&set, bodies.clone()).unwrap();
    assert_eq!(&back, f.ledger.document());
    assert_eq!(build_full(&back, &ModelMeta::default()).unwrap().0, set, "the same content is the same chunks");
}

/// Bytes of every sort: a real record, and it with places changed or cut off.
#[test]
fn damaged_bytes_give_an_error_or_another_value_and_never_a_panic() {
    let f = fixture();
    let mut names = Names::default();
    let mut read = 0;
    for tx in f.ledger.log() {
        let b = compact::write(&ecad_file::record::tx_value(tx).unwrap(), &mut names, tx.seq).unwrap();
        for i in 0..b.len().min(400) {
            assert!(compact::read::<Value>(&b[..i], &names).is_err(), "cut at {i}");
            for x in [0x01, 0x0F, 0x80, 0xFF] {
                let mut b = b.clone();
                b[i] ^= x;
                read += usize::from(compact::read::<Value>(&b, &names).is_ok());
                let _ = compact::carried(&b);
                let _ = compact::first_value(&b);
            }
        }
    }
    assert!(read > 0, "the form has no check of its own: the chain value and the chunk's hash are the check");
}

#[test]
fn hostile_bytes_take_no_room_and_no_stack() {
    let refused = |b: &[u8]| {
        assert!(compact::read::<Value>(b, &Names::default()).is_err());
        assert!(compact::carried(b).is_err());
    };
    // A list, an object and a text of more than there is.
    for k in [kind::LIST, kind::OBJECT, kind::TEXT] {
        refused(&[k | 0xF0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F]);
        refused(&[k | 0xF0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
    }
    // A million lists in each other.
    refused(&vec![kind::LIST | 1 << 4; 1_000_000]);
    // A name used so often that it stands for more than a body may hold.
    let mut b = vec![kind::LIST | 0xF0];
    let n = (64 << 20) / 60 + 2;
    let mut left = n - 15;
    while left > 0x7F {
        b.push((left & 0x7F) as u8 | 0x80);
        left >>= 7;
    }
    b.push(left as u8);
    b.extend([kind::NEW_NAME, 60]);
    b.extend([b'a'; 60]);
    b.extend(vec![kind::NAME; n]);
    b.pop();
    let e = compact::read::<Value>(&b, &Names::default()).unwrap_err().to_string();
    assert!(e.contains("stand for more than"), "{e}");
    // Not UTF-8, a name too long, not a finite number, bytes after the value.
    refused(&[kind::TEXT | 1 << 4, 0xFF]);
    refused(&[&[kind::NEW_NAME, 61][..], &[b'a'; 61]].concat());
    refused(&[&[kind::DOUBLE][..], &f64::NAN.to_le_bytes()].concat());
    refused(&[kind::NULL, kind::NULL]);
}
