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

/// The record format, the canonical form and the chain, pinned. A changed record needs a new schema
/// version ([`PIN`]) with an edit to these values.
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
    for record in records_of(f.ledger.log()) {
        prev = chain::tx_hash(&prev, &record);
    }
    let head = ("head", chain::hex(&prev));
    let want = [
        ("coil", "bb4d1a684aaf0e60e45df389ce4feab0a053c14e64bc5d223c386444b3603027"),
        ("d1", "bb4d1a684aaf0e60e45df389ce4feab0a053c14e64bc5d223c386444b3603027"),
        ("d2", "0890f358fd6195be9773ae5a2962f05a294826ef6f3e23af1868c9b2886ef65e"),
        // The head covers device, wire, page and project records; wires drawn as routes; cable cores
        // with their position; the representation roles; a connection point's owner and protective
        // earth; ConnectionPoint ops, `connection_points` fields and `jumper_bar` keys; a cable's
        // `tag`, `tag_fixed` and `description` as record fields; `NameVersion` naming a `PointName`
        // and typed revision records; a tag, location and function each with its state in one field;
        // one device of each device type with every field set and every switching kind (solid-state
        // and manual too); a potential's supply (L1 and 24V), a motor's rated voltage and frequency,
        // a fuse bank's ways (always stored); bounded free text with an empty number prefix left out; an
        // enclosure, its panel layout page, a rail, trunking, a cut-out, a dimension, datasheet values and
        // a footprint; a device's power values, an enclosure's heat conditions, a diversity group, a
        // potential fed by a device and a connection point's role set by `ModifyConnectionPoint`; a supply
        // current, a boost and a heater, a group counted by a factor, a heat-transfer entry and an
        // enclosure using it with its inside limit and a free-standing installation; a page's
        // background drawing; a cable whose From end is its wires' end B; a motor circuit breaker and an overload relay; a terminal's
        // point on one side of its circle; a revision scheme of two stages (P01 …, then letters with a dash first and
        // letters skipped) with a revision issued in the second; a symbol's text places (an anchored tag, a hidden label at
        // a point); a sub-part named by its parent; a wire type drawing its labels inline; a supplier on a device and on an item bought in packs; a screened cable's drain core; a rail's detail page (a view
        // of the plate cropped round it) and a note on a panel item; an additional main symbol; a change-over in a contact offer; a contact table hiding its descriptions, and a motor circuit breaker saying all three things of its own; a cable-type and a fuse list
        // page, what a fuse bank's output and a fuse terminal supply, a revision's checked and approved dates and a cable type's supplier and armour. A gland type with every field. A tag high-water mark, a part location, a cable's designation, gland, end without a gland and shield connected inside, and potentials by id.
        // Every part in one shape: a device's main part and accessories, a loose item's, a cable's and a cable type's,
        // an enclosure's and a rail's.
        // A busbar (poles, rated current) with a run linked to it, and a busbar tag prefix.
        // A terminal strip's typed data (its rail in order: an end stop, terminal blocks of each function with a marker, a
        // numbering of its own and a level label, a partition, an end plate that closes it; jumper bars, parts, terminal-type
        // parts and offer, sizes) and the project's strip defaults. An AI slot's channel points (U+, U-, Uv, I+).
        // A revision cloud: a closed polyline whose segments bulge. A field rule in a standard and one in the project's
        // settings. A PLC node's own slots, first slot and starts and a slot's own first channel, pins and bytes; a
        // cable's type as written with the cores it names; a wire's run length. A symbol's family
        // (`contacts`). A cable drawn as text (its form). A symbol's rating place (hidden, at an anchor). A route's wire label places (a list, one per leg moved).
        // A device's two symbols joined by a symbol link, the first leading. A symbol tag turned a quarter, a location box
        // whose label runs up its right edge, a hidden jumper bar, and a twist drawn as a cable mark. A route's wire label places are a list.
        // A panel busbar and a page of a band of two rails. A cable's from_end; a fuse bank output's own designation.
        // An item ticked as a consumable, and a rail as an item in metres with its stock length.
        // A panel layout page's labels: both rules, one dragged and one deleted.
        // What 3D last said of a panel: the enclosure (detached, two things left out), a rail, a trunking run, a
        // cut-out and a fitted plate that differ from ECAD's, a footprint moved since, a page with device detail off, and a page of two
        // walls with a hole in one.
        // A wire type with two sizes and every figure of one; a potential's wire type, colour, smallest size, look and test
        // pulse; the pulse a connection point expects and the one a channel gives. A PLC node's overview. The words of a type letter.
        // Two reference arrows with no name, linked with each other, and a cable's reference end with where it leads. An arrow's
        // symbol with a slot for each of its texts. How far the texts stand off, and a user field shown at one symbol.
        // The line a cable's core on a wire runs along.
        // A group of the parts list, a part placed in it and moved, and one placed in none. A test, and the setup that tests share.
        // The libraries of a project: a base, a standard with everything a copy holds, and a company's own.
        // A part taken from a library, with everything it says.
        // The user fields of a wire, a terminal block and a location, the kind and the printing of a field, and a report that joins rows.
        ("head", "5fb4ddbee5ae2c5e5b80828df420bd79d433769ca7e3b519bc78d2b68b374112"),
    ];
    for ((name, h), (wname, w)) in got.iter().chain(std::iter::once(&head)).zip(want) {
        assert_eq!((*name, h.as_str()), (wname, w), "a pinned hash changed");
    }
}

/// What the golden fixture is at [`ecad_file::SCHEMA_VERSION`]: the head hash of its transaction records, and the
/// hash of its snapshot (every chunk key with its chunk's hash, the chunks being serde's form of the model types).
/// **A format change changes one of the two hashes** (a record's fields or meaning, an op, the canonical form, or a model
/// type's shape as a snapshot stores it). `ecad_file::SCHEMA_VERSION` moves once per release: the first change after a
/// release bumps it, and this pin takes the new number and hashes; a later one in the same release renews the hashes at
/// that number. A changed hash under the number the last release wrote is the forgotten bump.
const PIN: Pin = Pin {
    version: 21,
    records: "5fb4ddbee5ae2c5e5b80828df420bd79d433769ca7e3b519bc78d2b68b374112",
    snapshot: "efd35573dd86ad4398f99061d7f90b7d43ddf11676117f806e9acb7fd1feccf4",
};

/// See [`PIN`].
struct Pin {
    version: u64,
    /// The head hash of the fixture's transaction records.
    records: &'static str,
    /// The hash of the fixture's snapshot chunk set.
    snapshot: &'static str,
}

/// The golden fixture's records head and snapshot hash, as this build writes them.
fn golden_hashes() -> (String, String) {
    use crate::common::*;
    use ecad_file::chain::{self, ChainKind};
    use ecad_file::chunks::{ModelMeta, build_full};
    let f = fixture();
    let mut prev = chain::seed(ChainKind::Project, PROJECT.0);
    let mut high = ecad_model::naming::tag::HighWater::default();
    for (tx, record) in f.ledger.log().iter().zip(records_of(f.ledger.log())) {
        prev = chain::tx_hash(&prev, &record);
        ecad_model::naming::tag::note_ops(&mut high, &tx.ops);
    }
    let (set, _) = build_full(f.ledger.document(), &ModelMeta { tag_high: high }).unwrap();
    // Key and hash of every chunk, in key order: the keys carry the bucketing, the hashes the bytes.
    let listed: String = set.chunks.iter().map(|(k, h)| format!("{k} {}\n", chain::hex(h))).collect();
    (chain::hex(&prev), chain::hex(&ecad_file::schema::chunk_hash(listed.as_bytes())))
}

#[test]
fn the_file_format_is_pinned_at_the_schema_version() {
    let (records, snapshot) = golden_hashes();
    let v = ecad_file::SCHEMA_VERSION;
    let ask = format!(
        "under SCHEMA_VERSION {v}: the file format changed. If the last release wrote version {v}, bump \
         `ecad_file::SCHEMA_VERSION` to {} (files of the old number are then refused); if it wrote an older one, the number \
         stays. Then make PIN {{ version: that number, records: \"{records}\", snapshot: \"{snapshot}\" }}",
        v + 1
    );
    assert_eq!(PIN.version, v, "the pin is for another number {ask}");
    assert_eq!(PIN.records, records, "the golden fixture's records head is {records} {ask}");
    assert_eq!(PIN.snapshot, snapshot, "the golden fixture's snapshot hash is {snapshot} {ask}");
}
