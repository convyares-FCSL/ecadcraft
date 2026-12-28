//! Laws of the stored form, checked on generated input (`proptest`):
//! - reading never panics, whatever the bytes: a stored transaction row (split, unpack, parse,
//!   decode), a record's bytes changed or a value put anywhere in it, and a model chunk's
//!   body all come back as a value or an error;
//! - the canonical form is idempotent: the canonical bytes of a value, parsed with numbers read as
//!   doubles (as RFC 8785 reads them) and made canonical again, are the same bytes. Read as JSON
//!   integers instead, a double of 2^53 or more can be refused the second time: its shortest digits
//!   (`41419587996328290`) name an integer no double holds exactly, and `canonical` refuses such
//!   integers. The file never makes a parsed record canonical again (a record's hash is over its
//!   stored bytes), so that reading does not occur; the last test here pins it.
//!
//! Real records come from the shared fixture's history. The default case counts keep everyday runs
//! fast; the `_at_length` tests repeat each law on many more cases, in the slow set.

use ecad_file::canonical::{CanonicalError, MAX_SAFE_INTEGER, canonical};
use ecad_file::chunks::{ModelMeta, assemble, build_full};
use ecad_file::compact::{self, Names};
use ecad_file::{pack, record, schema};
use std::sync::OnceLock;

use ecad_file::chunks::ChunkSet;
use ecad_file::steps::{BLOCK_STEPS, StepRow};
use proptest::prelude::*;
use serde_json::Value;

use crate::common::fixture;

/// The fixture's transactions as stored record values; made once.
fn records() -> &'static [Value] {
    static RECORDS: OnceLock<Vec<Value>> = OnceLock::new();
    RECORDS.get_or_init(made_records)
}

fn made_records() -> Vec<Value> {
    fixture().ledger.log().iter().filter_map(|tx| record::tx_value(tx).ok()).collect()
}

/// One stored transaction row read as a file reads it. Any outcome but a panic is allowed.
fn read_row(row: &[u8]) {
    let Ok(steps) = StepRow::read(100, row).and_then(|r| r.steps()) else { return };
    assert!(steps.len() <= BLOCK_STEPS);
    for step in steps {
        read_record(&step.record);
    }
}

/// A record's bytes read, by the names of the fixture's, and decoded. Any outcome but a panic is allowed.
fn read_record(bytes: &[u8]) {
    let _ = compact::carried(bytes);
    if let Ok(v) = record::value(bytes, &stored().1) {
        let _ = record::decode_tx(&v);
    }
}

/// The fixture's transactions as stored bytes, and the names they use; made once.
fn stored() -> &'static (Vec<Vec<u8>>, Names) {
    static STORED: OnceLock<(Vec<Vec<u8>>, Names)> = OnceLock::new();
    STORED.get_or_init(|| {
        let mut names = Names::default();
        (fixture().ledger.log().iter().filter_map(|tx| record::bytes(tx, &mut names).ok()).collect(), names)
    })
}

/// Every place in `v` a value can be put: each object member and array element, by JSON pointer.
fn places(v: &Value, at: String, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                let p = format!("{at}/{}", k.replace('~', "~0").replace('/', "~1"));
                out.push(p.clone());
                places(x, p, out);
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                let p = format!("{at}/{i}");
                out.push(p.clone());
                places(x, p, out);
            }
        }
        _ => {}
    }
}

/// Any JSON value: numbers whole and fractional, strings with any characters, nested a few deep.
fn json() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        any::<f64>().prop_filter_map("a finite number", |f| serde_json::Number::from_f64(f).map(Value::Number)),
        ".{0,12}".prop_map(Value::String),
        prop_oneof![Just("tx"), Just("checkpoint"), Just("AddPage"), Just("seq"), Just("ops")].prop_map(|s| Value::String(s.into())),
    ];
    leaf.prop_recursive(4, 64, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..8).prop_map(Value::Array),
            prop::collection::btree_map(".{0,8}", inner, 0..8).prop_map(|m| Value::Object(m.into_iter().collect())),
        ]
    })
}

/// Bytes changed at positions (taken modulo the length) of `bytes`.
fn changed(bytes: &[u8], edits: &[(usize, u8)]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let n = out.len();
    for (at, b) in edits {
        if let Some(x) = out.get_mut(at % n.max(1)) {
            *x = *b;
        }
    }
    out
}

fn arbitrary_rows(row: &[u8]) {
    read_row(row);
    read_record(row);
}

fn changed_records(which: usize, edits: &[(usize, u8)], cut: usize) {
    let all = &stored().0;
    let Some(record) = all.get(which % all.len().max(1)) else { return };
    let record = changed(record, edits);
    read_record(&record);
    read_record(record.get(..cut % (record.len() + 1)).unwrap_or_default());
    // The same record as a stored row, its packed bytes changed.
    let (flag, body) = pack::pack(&record);
    let row = schema::tx_value(flag, &[0; 32], &body);
    read_row(&changed(&row, edits));
}

fn records_with_a_value_put(which: usize, place: usize, value: Value) {
    let all = records();
    let Some(v) = all.get(which % all.len().max(1)) else { return };
    let mut spots = Vec::new();
    places(v, String::new(), &mut spots);
    let Some(at) = spots.get(place % spots.len().max(1)) else { return };
    let mut bad = v.clone();
    if let Some(slot) = bad.pointer_mut(at) {
        *slot = value;
    }
    let _ = record::decode_tx(&bad);
}

/// The fixture's model chunks: their set and each one's key and body; made once.
fn chunks() -> Option<&'static (ChunkSet, Vec<(String, Vec<u8>)>)> {
    static CHUNKS: OnceLock<Option<(ChunkSet, Vec<(String, Vec<u8>)>)>> = OnceLock::new();
    CHUNKS
        .get_or_init(|| {
            let f = fixture();
            let (set, new) = build_full(f.ledger.document(), &ModelMeta::default()).ok()?;
            let bodies = set
                .chunks
                .iter()
                .map(|(key, hash)| (key.clone(), new.iter().find(|c| &c.hash == hash).map(|c| c.body.clone()).unwrap_or_default()))
                .collect();
            Some((set, bodies))
        })
        .as_ref()
}

fn chunk_bodies(which: usize, body: &[u8]) {
    let Some((set, own)) = chunks() else { return };
    let n = own.len().max(1);
    let bodies = own.iter().enumerate().map(|(i, (key, b))| (key.clone(), if i == which % n { body.to_vec() } else { b.clone() })).collect();
    let _ = assemble(set, bodies);
}

/// `v` with every integer beyond [`MAX_SAFE_INTEGER`] read as the double it denotes.
fn as_doubles(v: Value) -> Value {
    match v {
        Value::Number(n) if n.as_u64().is_some_and(|u| u > MAX_SAFE_INTEGER) || n.as_i64().is_some_and(|i| i.unsigned_abs() > MAX_SAFE_INTEGER) => {
            n.as_f64().and_then(serde_json::Number::from_f64).map_or(Value::Number(n), Value::Number)
        }
        Value::Array(a) => Value::Array(a.into_iter().map(as_doubles).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, x)| (k, as_doubles(x))).collect()),
        other => other,
    }
}

/// canonical(parse(canonical(v))) == canonical(v), when `v` has a canonical form at all.
fn canonical_law(v: &Value) -> Result<(), TestCaseError> {
    let Ok(once) = canonical(v) else { return Ok(()) };
    let parsed: Value = serde_json::from_slice(&once).map_err(|e| TestCaseError::fail(format!("the canonical bytes do not parse: {e}")))?;
    let twice = canonical(&as_doubles(parsed)).map_err(|e| TestCaseError::fail(format!("the parsed canonical form has none: {e}")))?;
    prop_assert_eq!(String::from_utf8_lossy(&twice), String::from_utf8_lossy(&once));
    Ok(())
}

#[test]
fn the_fixture_gives_records_that_decode() {
    let all = records();
    assert!(all.len() > 3 && stored().0.len() == all.len(), "{} records", all.len());
    assert!(chunks().is_some_and(|(_, b)| b.len() > 3 && b.iter().all(|(_, body)| !body.is_empty())));
    for v in all {
        record::decode_tx(v).unwrap();
        canonical_law(v).unwrap();
    }
}

/// A double of 2^53 or more is written as its shortest digits; read back as a JSON integer, those
/// digits name an integer no double holds exactly, which `canonical` refuses.
#[test]
fn a_large_double_read_back_as_an_integer_has_no_canonical_form() {
    let once = canonical(&serde_json::json!(4.141958799632829e16)).unwrap();
    assert_eq!(once, b"41419587996328290");
    let parsed: Value = serde_json::from_slice(&once).unwrap();
    assert_eq!(canonical(&parsed), Err(CanonicalError::InexactInteger("41419587996328290".into())));
    assert_eq!(canonical(&as_doubles(parsed)).unwrap(), once);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    #[test]
    fn reading_arbitrary_bytes_never_panics(row in prop::collection::vec(any::<u8>(), 0..256)) {
        arbitrary_rows(&row);
    }

    #[test]
    fn reading_a_changed_record_never_panics(which in any::<usize>(), edits in prop::collection::vec((any::<usize>(), any::<u8>()), 1..6), cut in any::<usize>()) {
        changed_records(which, &edits, cut);
    }

    #[test]
    fn decoding_a_record_with_any_value_put_anywhere_never_panics(which in any::<usize>(), place in any::<usize>(), value in json()) {
        records_with_a_value_put(which, place, value);
    }

    #[test]
    fn reading_an_arbitrary_chunk_body_never_panics(which in any::<usize>(), body in prop::collection::vec(any::<u8>(), 0..256)) {
        chunk_bodies(which, &body);
    }

    #[test]
    fn the_canonical_form_is_idempotent(v in json()) {
        canonical_law(&v)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 5_000, ..ProptestConfig::default() })]

    #[test]
    #[ignore = "slow: 5,000 cases per law"]
    fn reading_arbitrary_bytes_never_panics_at_length(row in prop::collection::vec(any::<u8>(), 0..4096)) {
        arbitrary_rows(&row);
    }

    #[test]
    #[ignore = "slow: 5,000 cases per law"]
    fn reading_a_changed_record_never_panics_at_length(which in any::<usize>(), edits in prop::collection::vec((any::<usize>(), any::<u8>()), 1..24), cut in any::<usize>()) {
        changed_records(which, &edits, cut);
    }

    #[test]
    #[ignore = "slow: 5,000 cases per law"]
    fn decoding_a_record_with_any_value_put_anywhere_never_panics_at_length(which in any::<usize>(), place in any::<usize>(), value in json()) {
        records_with_a_value_put(which, place, value);
    }

    #[test]
    #[ignore = "slow: 5,000 cases per law"]
    fn reading_an_arbitrary_chunk_body_never_panics_at_length(which in any::<usize>(), body in prop::collection::vec(any::<u8>(), 0..4096)) {
        chunk_bodies(which, &body);
    }

    #[test]
    #[ignore = "slow: 5,000 cases per law"]
    fn the_canonical_form_is_idempotent_at_length(v in json()) {
        canonical_law(&v)?;
    }
}
