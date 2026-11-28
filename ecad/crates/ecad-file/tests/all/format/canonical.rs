//! Canonical form (RFC 8785), checksum and known-hash contracts.

use ecad_file::canonical::{CanonicalError, MAX_SAFE_INTEGER, canonical, es_number};
use serde_json::{Value, json};

#[test]
fn numbers_follow_ecmascript_number_to_string() {
    let cases: &[(f64, &str)] = &[
        (0.0, "0"),
        (-0.0, "0"),
        (1.0, "1"),
        (-1.0, "-1"),
        (0.1, "0.1"),
        (4.5, "4.5"),
        (0.002, "0.002"),
        (0.000001, "0.000001"),
        (1e-6, "0.000001"),
        (1e-7, "1e-7"),
        (1.5e-7, "1.5e-7"),
        (123456.789, "123456.789"),
        (333333333.3333333, "333333333.3333333"),
        (1e20, "100000000000000000000"),
        (123456789012345680000.0, "123456789012345680000"),
        (295147905179352830000.0, "295147905179352830000"),
        (1e21, "1e+21"),
        (1e23, "1e+23"),
        (1.5e300, "1.5e+300"),
        (9007199254740991.0, "9007199254740991"),
        (9007199254740992.0, "9007199254740992"),
        (5e-324, "5e-324"),
        (-5e-324, "-5e-324"),
        (1.7976931348623157e308, "1.7976931348623157e+308"),
        (-1.7976931348623157e308, "-1.7976931348623157e+308"),
        (std::f64::consts::PI, "3.141592653589793"),
        (std::f64::consts::FRAC_PI_2, "1.5707963267948966"),
    ];
    for (x, want) in cases {
        assert_eq!(es_number(*x).unwrap(), *want, "{x:e}");
        // Shortest round-trip: the text reads back to the same double.
        assert_eq!(want.parse::<f64>().unwrap(), if *x == 0.0 { 0.0 } else { *x });
    }
    assert_eq!(es_number(f64::NAN), Err(CanonicalError::NonFinite));
    assert_eq!(es_number(f64::INFINITY), Err(CanonicalError::NonFinite));
}

/// Doubles exactly halfway between two shortest digit strings: ECMAScript picks the even last
/// digit, where a round-half-up formatter (Rust's `{:e}`) picks the odd one. The expected strings
/// are Node.js `String(x)`; a local comparison of 260,000 such ties and 600,000 random doubles
/// against Node.js found no difference.
#[test]
fn ties_between_shortest_digits_choose_the_even_digit() {
    let cases: &[(u64, &str)] = &[
        (0x42e6_f7d5_21ea_90a4, "202029508023429.12"),
        (0x4315_ef1f_5e32_4ea9, "1543473128575914.2"),
        (0x4316_0f8c_28d9_ea81, "1552386035710624.2"),
        (0x42e3_63c8_0c04_17f4, "170554231365823.62"),
        (0x427c_9004_85f4_3c80, "1962804797251.7812"),
        (0x4241_e956_4d75_6200, "153858382570.76562"),
        (0x41dd_5a41_7d1f_4000, "1969817076.4882812"),
        (0x4177_1ead_9c54_0000, "24242905.770507812"),
        (0x4107_7585_2e80_0000, "192176.64770507812"),
        (0x409f_22c1_1000_0000, "1992.6885375976562"),
    ];
    for (bits, want) in cases {
        let x = f64::from_bits(*bits);
        assert_eq!(es_number(x).unwrap(), *want, "{bits:016x}");
        assert_eq!(es_number(-x).unwrap(), format!("-{want}"), "{bits:016x} negated");
        assert_eq!(want.parse::<f64>().unwrap(), x, "{want} round-trips");
    }
}

#[test]
fn integers_must_be_exact_doubles() {
    let ok = |v: Value| String::from_utf8(canonical(&v).unwrap()).unwrap();
    assert_eq!(ok(json!(MAX_SAFE_INTEGER)), "9007199254740991");
    assert_eq!(ok(json!(9_007_199_254_740_992u64)), "9007199254740992");
    assert_eq!(ok(json!(-42)), "-42");
    assert_eq!(ok(json!(1.0)), "1");
    for bad in [json!(9_007_199_254_740_993u64), json!(u64::MAX), json!(i64::MIN + 1)] {
        assert!(matches!(canonical(&bad), Err(CanonicalError::InexactInteger(_))), "{bad}");
    }
}

#[test]
fn keys_sort_by_utf16_and_strings_escape_minimally() {
    let v = json!({"\u{1F600}": 1, "\u{FF5E}": 2, "b": 3, "a": 4, "é": 5});
    let text = String::from_utf8(canonical(&v).unwrap()).unwrap();
    // UTF-16: "a" < "b" < "é" (U+00E9) < U+1F600 (D83D…) < U+FF5E. UTF-8 order would put U+FF5E first.
    assert_eq!(text, "{\"a\":4,\"b\":3,\"é\":5,\"\u{1F600}\":1,\"\u{FF5E}\":2}");
    let s = json!("q\" b\\ \u{8}\u{9}\u{a}\u{c}\u{d} \u{1} \u{1f} \u{7f} / ü");
    assert_eq!(String::from_utf8(canonical(&s).unwrap()).unwrap(), "\"q\\\" b\\\\ \\b\\t\\n\\f\\r \\u0001 \\u001f \u{7f} / ü\"");
    assert_eq!(String::from_utf8(canonical(&json!([null, true, false, []])).unwrap()).unwrap(), "[null,true,false,[]]");
}

#[test]
fn the_crc_has_its_known_values() {
    assert_eq!(ecad_file::crc32c(b""), 0);
    assert_eq!(ecad_file::crc32c(b"123456789"), 0xE306_9283);
}

/// The record format, the canonical form and the chain, pinned (brief 069: the golden version 1
/// file used to pin them; these values were checked against it, record for record, when it was
/// removed). Existing content hashes and chain values must never change: a changed
/// record needs a schema version and an upcast, not an edit to these values.
#[test]
fn record_and_definition_hashes_are_pinned() {
    use crate::common::*;
    use ecad_file::chain::{self, ChainKind};
    let f = fixture();
    let doc = f.ledger.document();
    let hex = |h: ecad_model::ContentHash| h.hex();
    let got = [
        ("coil", hex(ecad_file::definition_hash(&coil(3.0)).unwrap())),
        ("d1", hex(ecad_file::definition_hash(&doc.definitions()[&f.d1]).unwrap())),
        ("d2", hex(ecad_file::definition_hash(&doc.definitions()[&f.d2]).unwrap())),
    ];
    let mut prev = chain::seed(ChainKind::Project, PROJECT.0);
    for tx in f.ledger.log() {
        let v = ecad_file::record::tx_value(tx, &prev).unwrap();
        prev = chain::tx_hash(&canonical(&v).unwrap());
    }
    let head = ("head", chain::hex(&prev));
    let want = [
        ("coil", "bb4d1a684aaf0e60e45df389ce4feab0a053c14e64bc5d223c386444b3603027"),
        ("d1", "bb4d1a684aaf0e60e45df389ce4feab0a053c14e64bc5d223c386444b3603027"),
        ("d2", "07a2ac5ece005a559bd3731a052dfe1adec94820e426a43fc0f411dbb27711b4"),
        // Design 072 F14, F20 (lanes B, C, D, E, G) and lane D F2c: device, wire, page and project records, wires drawn as routes,
        // cable cores with their position; F3′ (lane B): the representation roles; lane F F1b: a
        // connection point's owner.
        // 0.2.3 structure move: ConnectionPoint ops, `connection_points` fields, `jumper_bar` keys.
        // 0.2.3 S1 (#2): a cable's `tag`, `tag_fixed` and `description` are record fields.
        // 0.2.3 S4 (#37): `NameVersion` names a `PointName` (typed rev or version), revision records are typed.
        // 0.2.3 S6 (#3): a tag, location and function each carry their state in one field (`tag`, `location`, `function`).
        // 0.2.3 #108: the fixture holds one device of each device type, every field set.
        // 0.2.3 D4: a potential's supply (L1 and 24V in the fixture); a motor's rated voltage and frequency;
        // a fuse bank's ways (always stored).
        // 0.2.3 S3: a connection point's protective earth.
        // The fixture holds every switching kind (solid-state and manual too): a fixture change, the same format.
        // Version 5: bounded free text; an empty number prefix is left out.
        ("head", "cf2edf78ef65819f01c1ba6ed55d99921ff474e04861a39ad2f3f6fd37dee3a9"),
    ];
    for ((name, h), (wname, w)) in got.iter().chain(std::iter::once(&head)).zip(want) {
        assert_eq!((*name, h.as_str()), (wname, w), "a pinned hash changed");
    }
}

/// Every format number with what the golden fixture is under it: the head hash of its
/// transaction records, and the hash of its snapshot (every chunk key with its chunk's hash, the
/// chunks being serde's form of the model types). **A format change bumps
/// `ecad_file::SCHEMA_VERSION`** (a record's fields or meaning, an op, the canonical form, or a
/// model type's shape as a snapshot stores it): one of the two hashes then changes, and this table
/// gets a new row with the new number. A changed hash under an unchanged number is the forgotten
/// bump. Versions before 4 pinned the records only.
// Version 2 covers S4 and S6 (nothing was released between them); version 3 also covers the
// fixture's device types (#108), added before it was released; version 4 covers all of D4's device
// data (one bump for the whole step). Its hashes moved when the fixture grew to every switching kind: a fixture
// change, the same format. Version 5 drops the version row's `tag_rule`, which neither hash covers, and bounds
// the free text (an empty number prefix is left out), which moves both; the rest of 0.2.4's format changes join
// version 5 and move its hashes.
const SCHEMA_PINS: &[Pin] = &[
    Pin { version: 2, records: "f88ba5855208482324e6b53cdaab1b811118b4a4758760c253e4cd2f5434e274", snapshot: None },
    Pin { version: 3, records: "96de20a9092caebb7a4ea458b36ead83e5abfe081d3d68d482946a444f52735b", snapshot: None },
    Pin {
        version: 4,
        records: "dad7722f651b3f897bb05a0a85089d468ffb85ef0b3c167391fe1be701b09299",
        snapshot: Some("da9567ebdac3b81ef4b68f2b6a431f8af77cc394936d9d54d6b53879096dec71"),
    },
    Pin {
        version: 5,
        records: "cf2edf78ef65819f01c1ba6ed55d99921ff474e04861a39ad2f3f6fd37dee3a9",
        snapshot: Some("378d759bd43d601dfb8a8245c4cd79d85fc60d3588e2021ab209c0f43d79c141"),
    },
];

/// One row of [`SCHEMA_PINS`].
struct Pin {
    version: u64,
    /// The head hash of the fixture's transaction records.
    records: &'static str,
    /// The hash of the fixture's snapshot chunk set.
    snapshot: Option<&'static str>,
}

/// The golden fixture's records head and snapshot hash, as this build writes them.
fn golden_hashes() -> (String, String) {
    use crate::common::*;
    use ecad_file::chain::{self, ChainKind};
    use ecad_file::chunks::{ModelMeta, build_full};
    let f = fixture();
    let mut prev = chain::seed(ChainKind::Project, PROJECT.0);
    let mut high = ecad_model::naming::tag::HighWater::default();
    for tx in f.ledger.log() {
        let v = ecad_file::record::tx_value(tx, &prev).unwrap();
        prev = chain::tx_hash(&canonical(&v).unwrap());
        ecad_model::naming::tag::note_ops(&mut high, &tx.ops);
    }
    let (set, _) = build_full(f.ledger.document(), &ModelMeta { tag_high: high }).unwrap();
    // Key and hash of every chunk, in key order: the keys carry the bucketing, the hashes the bytes.
    let listed: String = set.chunks.iter().map(|(k, h)| format!("{k} {}\n", chain::hex(h))).collect();
    (chain::hex(&prev), chain::hex(&ecad_file::schema::chunk_hash(listed.as_bytes())))
}

#[test]
fn the_schema_version_is_bumped_with_every_format_change() {
    let (records, snapshot) = golden_hashes();
    let v = ecad_file::SCHEMA_VERSION;
    let pin = SCHEMA_PINS.iter().find(|p| p.version == v);
    let ask = format!(
        "under SCHEMA_VERSION {v}: the file format changed, so bump `ecad_file::SCHEMA_VERSION` (files of the old number then \
         open read-only as an older format) and add Pin {{ version: {}, records: \"{records}\", snapshot: Some(\"{snapshot}\") }} \
         to SCHEMA_PINS; if only the number is new, add its row",
        v + 1
    );
    assert_eq!(pin.map(|p| p.records), Some(records.as_str()), "the golden fixture's records head is {records} {ask}");
    assert_eq!(pin.and_then(|p| p.snapshot), Some(snapshot.as_str()), "the golden fixture's snapshot hash is {snapshot} {ask}");
}
