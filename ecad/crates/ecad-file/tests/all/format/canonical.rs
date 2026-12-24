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

/// The record format, the canonical form and the chain, pinned. Existing content hashes and chain
/// values must never change: a changed record needs a schema version and an upcast, not an edit to
/// these values.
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
        ("d2", "644c2ecfb6126ce3e0efef056cc979353acc10e45882e62cf3f4f3badc6e8db0"),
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
        // potential fed by a device and a connection point's role and polarity set by `ModifyConnectionPoint`; a supply
        // current, a peak limit and a heater, a group counted by a factor, a heat-transfer entry and an
        // enclosure using it with its inside limit and a free-standing installation; an underlay with its
        // drawing map; a cable whose cabinet end is its wires' end B; a motor circuit breaker and an overload relay; a terminal's
        // point on one side of its circle; a revision scheme of two stages (P01 …, then letters with a dash first and
        // letters skipped) with a revision issued in the second; a symbol's text places (an anchored tag, a hidden label at
        // a point); a sub-part named by its parent; a wire type drawing its labels inline; a supplier on a device and on an item bought in packs; a screened cable's drain core; a rail's detail page (a view
        // of the plate cropped round it) and a note on a panel item; an additional main symbol with a description; a change-over in a contact offer; a contact table hiding its descriptions; a cable-type and a fuse list
        // page, what a fuse bank's output and a fuse terminal supply, a revision's checked and approved dates and a cable type's supplier and armour. A gland type with every field. A tag high-water mark, a part location, a cable's gland, end without a gland and shield connected inside, and potentials by id.
        // Every part in one shape: a device's main part and accessories, a loose item's, a cable's and a cable type's,
        // an enclosure's and a rail's.
        // A busbar (poles, rated current) with a run linked to it, and a busbar tag prefix.
        // A terminal strip's typed data (its rail in order: an end stop, terminal blocks of each function with a marker, a
        // numbering of its own and a level label, a partition, an end plate that closes it; jumper bars, parts, terminal-type
        // parts and offer, sizes) and the project's strip defaults. An AI card's channel points (U+, U-, Uv, I+).
        // A revision cloud: a closed polyline whose segments bulge. A field rule in a standard and one in the project's
        // settings. A PLC rack's own slots, first slot and starts and a card's own first channel, pins and bytes; a
        // cable's type as written with the cores it names; a wire's run length. A symbol's family
        // (`contacts`). A cable drawn as text (its form). A symbol's rating place (hidden, at an anchor). A route's wire label places (a list, one per leg moved).
        // A device's two symbols joined by a symbol link, the first leading. A symbol tag turned a quarter, a location box
        // whose label runs up its right edge, a hidden jumper bar, and a twist drawn as a cable mark. A route's wire label places are a list.
        // A panel busbar and a page of a band of two rails. A cable's from_end; a fuse bank output's own designation.
        // An item ticked as a consumable, and a rail as an item in metres with its stock length.
        // A panel layout page's labels: both rules, one dragged and one deleted.
        ("head", "e63c6f5bf45712471d9cc55c6738f003a63f9b50d6c057136dbb8e92af3fc05d"),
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
// Version 2: typed revision names, and a tag, location and function each with its state in one
// field. Version 3: the fixture's device types. Version 4: each device type's data, with the
// fixture holding every switching kind. Version 5: no `tag_rule` in the version row (neither hash
// covers it) and bounded free text with an empty number prefix left out (which moves both);
// format changes not yet released (the panel layout, power and underlay records among them) join version 5 and move its hashes.
// Version 6: a cable's cabinet end. Version 7: the motor circuit breaker and overload relay kinds. Version 8: a
// terminal's points on the sides of its circle. Version 9: typed core offers. Version 10: a datasheet size's depth
// and the revision scheme. Version 11: a symbol's text places and terminal clamps.
// Version 12: a device's sub-part relation (`part_of`), a wire type's label form (`label_form`), a device's and an item's
// `supplier`, an item's `pack`, a core's `drain` purpose, a panel layout page's `view` (one face, a crop round a rail),
// a panel item's `note` (a cut-out's note moved there from its kind), the `additional` part role, the `cable-types`
// and `fuses` page kinds, a fuse bank's `serves`, a revision's `checked_date` and `approved_date`, a cable type's
// `supplier` and `article_number`, a symbol's `description`, an item stored with no `description`, and an enclosure's
// and a rail's or trunking run's `part` as a part line. Also typed: the project's tag high-water marks (`numbering_high`), a
// device's `part_locations`, a cable's planned `ends`, and potentials by id (a table row's `id`; a
// wire's, route's and wire type's `potential`); the offer's `co` pole kind, a switching device's
// `contact_table_descriptions` and the slot texts `contact_label.n` and `contact_place`. A terminal strip's typed data
// (jumper bars, accessories, parts, terminal-type parts and offer, sizes, level labels) and the project's strip defaults; the
// required-field rules (`fields`) of the standard and of the project's settings, and the `SetFieldRule` op. A symbol's
// `family` as a typed word (`other` among them). A symbol's `texts.rating` (a fuse terminal's rating place and shown). A cable's `form`. A
// route's `label_at`. A device's `symbol_links`. A representation role `cable-mark`.
// Version 13: which checks are on (`checks`) in the project's settings and the standard, the ignored findings of Checks
// (`ignored`), the `SetCheckSwitch` and `SetIgnore` ops, a revision's `left_out`, and a connector's `ignored` gone. The `gland` style catalogue; a cable end's gland names a gland type or says there is
// none, with `shield_inside` beside it; a cable type's `armoured`, its `gland` gone. A terminal strip's `items` and a jumper
// bar's `ends`.
// A part line's `packs` and `on_bom`, a cable's `supplied`, and the orders typed on the BOM (`SetBomOrder`).
// A connection point's and a symbol point's `polarity`; a device's and a symbol's `has_polarity`.
// A style record's `kind` (`custom`: one object's own values).
// A page's `panel_labels`: the fixture's rail detail page has both rules, a dragged label and a deleted one.
// A PLC slot's one stated `plc_type`, its groups each with a signal of their own kind, and a channel's `signal`,
// `range`, `safety` and `not_used`; the fixture has a mixed slot.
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
        records: "79d00f0c4375a69b6361a6a6ffdbf2f76295e4d2caa374a6c97d9eef7b7df0ff",
        snapshot: Some("554ecb87df6c709fc3c0c43290a846af2d5fa9de346893274da1c39cabdf9a8b"),
    },
    Pin {
        version: 6,
        records: "7ac689b8164fe291451b3fb49c163fd9a1fee7a17087becce70a88771fe07a05",
        snapshot: Some("e4c34a140f472b37d10c447252c3deecd8a6bea63199cd64035bc422aa8940cb"),
    },
    // A route's potential, left out when none: the fixture has none, so only the number moves.
    Pin {
        version: 7,
        records: "7ac689b8164fe291451b3fb49c163fd9a1fee7a17087becce70a88771fe07a05",
        snapshot: Some("e4c34a140f472b37d10c447252c3deecd8a6bea63199cd64035bc422aa8940cb"),
    },
    Pin {
        version: 8,
        records: "f293808323a1fa194e62db289547523cdf1dfe55c193f0ec5d07637c180eb6d1",
        snapshot: Some("b217afec854132c4454006b1e624addc8264fd390710a92d074807fb382849c8"),
    },
    // Typed core offers and a core's size and group; a terminal strip's numbering: the
    // fixture has none, so only the number moves.
    Pin {
        version: 9,
        records: "f293808323a1fa194e62db289547523cdf1dfe55c193f0ec5d07637c180eb6d1",
        snapshot: Some("b217afec854132c4454006b1e624addc8264fd390710a92d074807fb382849c8"),
    },
    Pin {
        version: 10,
        records: "96332cff0b18fc4c9d98c6755ae5da70e8d57cd648304de908a492c52d4e2484",
        snapshot: Some("aba0f552da7d5fe7d1677176a6053fb2297cb1f2c7821826e435a0eb2a59fa41"),
    },
    Pin {
        version: 11,
        records: "368b96a7127503be83e9225a04e3b0779af9e40d07318b90f6e074045c1a35c2",
        snapshot: Some("4862dc59025932cd4ce213967124b2054460b59ff00a2c0dadb9ac7add97596a"),
    },
    Pin {
        version: 12,
        records: "8e4a47e86bde1571e7d840cd2c6bba7e98885876b877ab0aa62b9dd4c03bb54e",
        snapshot: Some("aabdebf36d4b35af68311675ddd660a9e4d9497cd1326f0d20aaa045c7d03b38"),
    },
    Pin {
        version: 13,
        records: "e63c6f5bf45712471d9cc55c6738f003a63f9b50d6c057136dbb8e92af3fc05d",
        snapshot: Some("bb799e535e99214f45d57dea98bef24eee3f6c97bccff1be1b9151f880cd9b01"),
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
