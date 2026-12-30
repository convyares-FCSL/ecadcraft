//! Circuit rating checks, run through the commands.
//!
//! **Every table and datasheet value in this file is synthetic**, made up to exercise the
//! arithmetic; none is a value from a standard. The expected numbers follow from them
//! by the formulas in the rating checks.
//!
//! What the rating checks cover: the Datasheet, Table and Manual bases, volt drop and its limit,
//! rounding, the 40 °C panel and 30 °C field defaults, a missing bundling value, the protective
//! device reader and trace, Checks rows with fixes, update maps, rating tables and hostile values.
//!
//! **Every number here is made up**: no value from IEC 60364-5-52, BS 7671 or any
//! other standard, and no temperature that would reproduce a standard's tabulated factor (the
//! 40 °C and 35 °C against a 30 °C reference would give computed factors equal to
//! published ones; this file uses a 20 °C reference, an 80 °C conductor and odd temperatures
//! instead). Every expected result is worked by hand below from the formulas, not from the
//! code:
//!
//! - k_temp = round2(sqrt((θmax − θ) / (θmax − θref))), capped at 1.00 (Datasheet), uncapped
//!   (Table, computed ambient, θref 30).
//! - Iz = rating × k1 × k2 with the factors already rounded; displayed to 0.1 A half up, with an
//!   extra digit within 0.05 A of In.
//! - R_θ = R20 × (1 + 0.00393 × (θmax − 20)); mV/A/m = 2 R_θ (ac1, dc) or √3 R_θ (ac3);
//!   ΔU = mV/A/m × I × L / 1000; ΔU % = 100 ΔU / U.

use crate::common::pts;
use crate::common::{H, id, reopen};
use crate::plc::contracts::placed;
use ecad_electrical::circuits;
use ecad_electrical::devices::ratings::dataset;
use ecad_model::{CableId, DeviceId, WireId};
use serde_json::{Value, json};

/// A synthetic rating table (not from any standard).
pub(crate) const SYNTHETIC: &str = "kind,a,b,c,d,value\n\
# synthetic values for tests; not from any standard\n\
capacity,E,pvc,3,1.5,20\n\
grouping,E,3,0.90\n\
resistance,5,0.75,20.0\n\
resistance,5,1.0,15.0\n\
resistance,5,1.5,10.0\n";

fn checks_of(h: &mut H, kind: &str) -> Vec<Value> {
    h.run("checks", json!({"kinds": [kind], "limit": 2000})).unwrap_or_else(|e| panic!("checks {kind}: {e}"))["checks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn rating_rows(h: &mut H) -> Vec<Value> {
    let all = h.run("checks", json!({"limit": 2000})).unwrap()["checks"].as_array().cloned().unwrap_or_default();
    all.into_iter().filter(|c| c["kind"].as_str().is_some_and(|k| k.starts_with("rating-") || k == "voltdrop-over")).collect()
}

fn texts(rows: &[Value]) -> Vec<String> {
    rows.iter().map(|r| r["text"].as_str().unwrap_or_default().to_string()).collect()
}

fn place(h: &mut H, symbol: &str, at: [f64; 2], tag: &str) -> DeviceId {
    id(&h.run("place", json!({"symbol": symbol, "at": at, "tag": tag})).unwrap_or_else(|e| panic!("place {symbol}: {e}")), "device")
}

fn wire(h: &mut H, points: &[(f64, f64)]) -> WireId {
    id(&h.wire_pp(points).unwrap_or_else(|e| panic!("wire {points:?}: {e}")), "wire")
}

fn setprop(h: &mut H, what: &str, idv: String, key: &str, value: Value) {
    h.run("setprop", json!({what: idv, "key": key, "value": value})).unwrap_or_else(|e| panic!("setprop {key}: {e}"));
}

fn ratings(h: &mut H, p: Value) -> Value {
    h.run("ratings", p.clone()).unwrap_or_else(|e| panic!("ratings {p}: {e}"))["ratings"][0].clone()
}

/// The trace fixture: -Q01 (mcb1) → -K01 (power3, 3–4) → L2-03 →
/// -X01 (terminal) → -W01's core → -M01's terminal. -Q01 at (50, 100): pins 1 (50, 110), 2 (50, 95);
/// -K01 at (50, 50): pins 3 (50, 55), 4 (50, 45); -X01 at (50, 0); -X02 at (150, 0).
struct Fx {
    h: H,
    q01: DeviceId,
    l2: WireId,
    core: WireId,
    w01: CableId,
}

fn fixture() -> Fx {
    let mut h = H::new(57);
    let q01 = place(&mut h, "mcb1", [50.0, 100.0], "-Q01");
    let _k01 = place(&mut h, "power3", [50.0, 50.0], "-K01");
    let _x01 = place(&mut h, "terminal_block", [50.0, 0.0], "-X01");
    let _x02 = place(&mut h, "terminal_block", [150.0, 0.0], "-X02");
    setprop(&mut h, "device", q01.hex(), "rating", json!("4A C"));
    let _feed = wire(&mut h, &[(50.0, 95.0), (50.0, 55.0)]);
    let l2 = wire(&mut h, &[(50.0, 45.0), (50.0, 0.0)]);
    h.run("potential", json!({"wire": l2.hex(), "value": "L2"})).unwrap();
    let core = wire(&mut h, &[(50.0, 0.0), (150.0, 0.0)]);
    let w01: CableId = id(&h.run("cableslash", json!({"from": [100, -5], "to": [100, 5], "tag": "-W01"})).unwrap(), "cable");
    Fx { h, q01, l2, core, w01 }
}

/// The panel wire of 2.5 mm² rated 27 A at 30 °C, 70 °C (synthetic); project panel 40 °C.
fn rate_wire_type(h: &mut H) {
    h.rate_panel_wire("2.5", 27.0);
}

// ------------------------------------------------------------------------------- parsing

// ------------------------------------------------------------------------------- checks

#[test]
fn datasheet_pass_then_under_then_undo() {
    let mut f = fixture();
    rate_wire_type(&mut f.h);
    f.h.run("setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": "40"})).unwrap();
    f.h.run("rating", json!({"wire": f.l2.hex(), "bundling": "0.80"})).unwrap();
    let r = ratings(&mut f.h, json!({"wire": f.l2.hex()}));
    assert_eq!(r["basis"], json!("datasheet"), "{r}");
    assert!((r["iz"].as_f64().unwrap() - 18.792).abs() < 1e-9, "{r}");
    assert_eq!(r["summary"], json!("18.8 A \u{2265} 4 A"), "{r}");
    assert_eq!(r["device"]["tag"], json!("-Q01"));
    assert_eq!(r["device"]["how"], json!("traced"));
    let panel = r["factors"].as_array().unwrap().iter().find(|f| f["name"] == "panel").cloned().unwrap();
    assert_eq!(panel["factor"], json!(0.87));
    assert!(checks_of(&mut f.h, "rating-under").is_empty());
    setprop(&mut f.h, "device", f.q01.hex(), "rating", json!("C20"));
    let under = texts(&checks_of(&mut f.h, "rating-under"));
    assert_eq!(under.len(), 1, "{under:?}");
    assert!(under[0].ends_with("carries 18.8 A; -Q01 is 20 A"), "{under:?}");
    f.h.cmdline("u");
    assert!(checks_of(&mut f.h, "rating-under").is_empty());
}

#[test]
fn table_basis_and_volt_drop_with_the_synthetic_table() {
    let mut f = fixture();
    let t = f.h.run("ratingtable", json!({"name": "Test (synthetic)", "source": "made up for tests", "csv": SYNTHETIC})).unwrap();
    f.h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    setprop(&mut f.h, "cable", f.w01.hex(), "cores", json!("H07RN-F 4G1.5"));
    setprop(&mut f.h, "cable", f.w01.hex(), "length", json!("12 m"));
    f.h.run("rating", json!({"cable": f.w01.hex(), "basis": "table", "method": "E", "ambient": 35, "grouped": 3, "system": "ac3", "voltage": 400}))
        .unwrap();
    let r = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
    assert!((r["iz"].as_f64().unwrap() - 16.92).abs() < 1e-9, "{r}");
    assert_eq!(r["iz_shown"], json!("16.9 A"));
    assert_eq!(r["table"]["name"], json!("Test (synthetic)"));
    let amb = r["factors"].as_array().unwrap().iter().find(|f| f["name"] == "ambient").cloned().unwrap();
    assert_eq!(amb["factor"], json!(0.94), "{r}");
    assert!(amb["from"].as_str().unwrap().contains("computed"), "{amb}");
    assert_eq!(r["device"]["tag"], json!("-Q01"));
    assert_eq!(r["voltdrop"]["shown"], json!("0.2 %"), "{r}");
    assert_eq!(r["voltdrop"]["why"], json!("-Q01 rating"));
    assert_eq!(checks_of(&mut f.h, "rating-assumed").len(), 1);
    // A typed load over the device.
    f.h.run("rating", json!({"cable": f.w01.hex(), "current_drawn": "5"})).unwrap();
    assert_eq!(checks_of(&mut f.h, "rating-load-over").len(), 1);
    let r = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
    assert_eq!(r["voltdrop"]["shown"], json!("0.3 %"), "{r}");
    assert_eq!(r["voltdrop"]["why"], json!("typed"));
    let _ = f.core;
}

/// docs/user/cables.md, "Cores of more than one size": a cable is rated by the thinnest core its protective device feeds.
#[test]
fn a_cable_is_rated_by_the_size_of_the_cores_its_device_feeds() {
    let mut f = fixture();
    let t = f.h.run("ratingtable", json!({"name": "Test (synthetic)", "csv": SYNTHETIC})).unwrap();
    f.h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    setprop(&mut f.h, "cable", f.w01.hex(), "cores", json!("H07RN-F 4G1.5"));
    setprop(&mut f.h, "cable", f.w01.hex(), "length", json!("12 m"));
    f.h.run("rating", json!({"cable": f.w01.hex(), "basis": "table", "method": "E", "ambient": 35, "grouped": 3, "system": "ac3", "voltage": 400}))
        .unwrap();
    let all = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
    // The core that is fed is the first; a thin core beside it changes nothing.
    f.h.run("coreedit", json!({"cable": "-W01", "cores": ["2", "3"], "size": "0.75"})).unwrap();
    let beside = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
    assert_eq!((iz(&beside), vd_volts(&beside)), (iz(&all), vd_volts(&all)));
    f.h.run("coreedit", json!({"cable": "-W01", "cores": ["1"], "size": "0.75"})).unwrap();
    let thin = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
    assert_eq!(thin["size"], json!(0.75), "{thin}");
    assert!((vd_volts(&thin).unwrap() / vd_volts(&all).unwrap() - 2.0).abs() < 1e-6, "twice the resistance: {thin}");
    f.h.check();
}

/// A cable of the synthetic table on `f`'s core `-W01`, 12 m long, with the cores `cores`.
fn by_table(f: &mut Fx, cores: &str) {
    let csv = format!("{SYNTHETIC}capacity,E,pvc,3,0.75,12\ncapacity,E,pvc,3,2.5,27\nresistance,5,2.5,6.0\n");
    let t = f.h.run("ratingtable", json!({"name": "Test (synthetic)", "csv": csv})).unwrap();
    f.h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    setprop(&mut f.h, "cable", f.w01.hex(), "cores", json!(cores));
    setprop(&mut f.h, "cable", f.w01.hex(), "length", json!("12 m"));
    f.h.run("rating", json!({"cable": f.w01.hex(), "basis": "table", "method": "E", "system": "ac3", "voltage": 400})).unwrap();
}

/// docs/design/wires.md, "Which one wins": a core's own size, then the cable's own cores, then its cable type's.
#[test]
fn a_cable_is_rated_by_its_own_cores_before_its_types_size() {
    let mut f = fixture();
    by_table(&mut f, "4G1.5");
    let own = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
    assert_eq!(own["size"], json!(1.5), "{own}");
    let ty =
        f.h.run(
            "setstyle",
            json!({"catalogue": "cable", "new": true, "name": "Thick", "fields": {"size": "2.5", "conductor_class": "5", "max_temperature": "70"}}),
        )
        .unwrap();
    f.h.run("rating", json!({"cable": f.w01.hex(), "cable_type": ty["id"]})).unwrap();
    let typed = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
    assert_eq!((typed["size"].clone(), iz(&typed), vd_volts(&typed)), (json!(1.5), iz(&own), vd_volts(&own)), "{typed}");
    // With no cores of its own it has its type's.
    f.h.run("cableedit", json!({"cable": f.w01.hex(), "set": {"cores": "4G"}})).unwrap();
    assert_eq!(ratings(&mut f.h, json!({"cable": f.w01.hex()}))["size"], json!(2.5));
    f.h.run("coreedit", json!({"cable": "-W01", "cores": ["1"], "size": "0.75"})).unwrap();
    assert_eq!(ratings(&mut f.h, json!({"cable": f.w01.hex()}))["size"], json!(0.75));
    f.h.checks_as_built("each edit rated the cable again");
    f.h.check();
}

/// Two cables between the same two terminals share the current by the size of their cores, whatever their cable types say.
#[test]
fn cables_in_parallel_share_by_the_size_their_cores_have() {
    let mut f = fixture();
    by_table(&mut f, "4G1.5");
    wire(&mut f.h, &[(50.0, 0.0), (50.0, -20.0), (150.0, -20.0), (150.0, 0.0)]);
    let w02: CableId = id(&f.h.run("cableslash", json!({"from": [100, -25], "to": [100, -15], "tag": "-W02"})).unwrap(), "cable");
    setprop(&mut f.h, "cable", w02.hex(), "cores", json!("4G1.5"));
    setprop(&mut f.h, "cable", w02.hex(), "length", json!("12 m"));
    let limit = |h: &mut H| ratings(h, json!({"cable": w02.hex()}))["sized_for"].clone();
    let half = limit(&mut f.h);
    assert_eq!(half["amps"], json!(2.0), "{half}");
    let ty = f.h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Thick", "fields": {"size": "2.5"}})).unwrap();
    f.h.run("rating", json!({"cable": f.w01.hex(), "cable_type": ty["id"]})).unwrap();
    assert_eq!(limit(&mut f.h), half);
    f.h.checks_as_built("the cable beside it is rated again");
}

/// docs/user/cables.md, "Cores of more than one size": a cable with no cable type is rated by the sizes of its cores, however
/// they are named, and what is missing is named.
#[test]
fn a_cable_with_named_cores_is_rated_when_their_sizes_are_known() {
    for (cores, first, others) in [("BN, BK, GY", "BN", ["BK", "GY"]), ("1, 2, 1a", "1", ["2", "1a"])] {
        let mut f = fixture();
        by_table(&mut f, cores);
        let none = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
        assert_eq!((none["size"].clone(), none["iz"].clone()), (Value::Null, Value::Null), "{none}");
        f.h.run("rating", json!({"cable": f.w01.hex(), "basis": null, "method": null, "system": null, "voltage": null})).unwrap();
        f.h.run("setdefault", json!({"key": "rating.method", "level": "project", "value": "E"})).unwrap();
        // The core that carries the current has no size: the row says so, and nothing is taken from the others.
        f.h.run("coreedit", json!({"cable": "-W01", "cores": others, "size": "1.5"})).unwrap();
        let part = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
        assert_eq!((part["size"].clone(), part["iz"].clone()), (Value::Null, Value::Null), "{part}");
        let said = texts(&checks_of(&mut f.h, "rating-no-table"));
        assert!(said.iter().any(|t| t.contains("no size to look up")), "{said:?}");
        f.h.run("coreedit", json!({"cable": "-W01", "cores": [first], "size": "1.5"})).unwrap();
        f.h.run("rating", json!({"cable": f.w01.hex(), "system": "ac3", "voltage": 400})).unwrap();
        let known = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
        assert_eq!((known["size"].clone(), iz(&known)), (json!(1.5), 20.0), "{known}");
        assert!(vd_volts(&known).is_some(), "{known}");
        f.h.checks_as_built("each edit rated the cable again");
        f.h.check();
    }
}

#[test]
fn volt_drop_over_names_the_larger_size() {
    let mut f = fixture();
    let t = f.h.run("ratingtable", json!({"name": "Test (synthetic)", "csv": SYNTHETIC})).unwrap();
    f.h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    let ty = f.h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Sensor 0.75", "fields": {"size": "0.75", "conductor_class": "5", "max_temperature": "70"}})).unwrap();
    f.h.run(
        "rating",
        json!({"cable": f.w01.hex(), "cable_type": ty["id"], "system": "dc", "voltage": 24, "current_drawn": "0.5", "basis": "manual", "manual": "10"}),
    )
    .unwrap();
    setprop(&mut f.h, "cable", f.w01.hex(), "length", json!("60 m"));
    let over = texts(&checks_of(&mut f.h, "voltdrop-over"));
    assert_eq!(over.len(), 1, "{over:?}");
    assert!(over[0].ends_with("drops 6.0 % at 0.5 A; limit 5 % (1 mm\u{b2} would drop 4.5 %)"), "{over:?}");
    f.h.run("rating", json!({"cable": f.w01.hex(), "vd_limit": 7})).unwrap();
    assert!(checks_of(&mut f.h, "voltdrop-over").is_empty());
}

/// Above 16 mm² the reactance counts and no volt drop is worked out, so no such size is offered with a figure: the row says how
/// far it was looked.
#[test]
fn no_size_is_offered_above_the_largest_a_volt_drop_is_worked_out_for() {
    let mut f = fixture();
    let csv = "kind,a,b,c,d,value\nresistance,5,10,2.0\nresistance,5,16,1.25\nresistance,5,25,0.8\nresistance,5,35,0.5\n";
    let t = f.h.run("ratingtable", json!({"name": "Test (synthetic)", "csv": csv})).unwrap();
    f.h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    let ty = f.h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Feeder 10", "fields": {"size": "10", "conductor_class": "5", "max_temperature": "70"}})).unwrap();
    f.h.run(
        "rating",
        json!({"cable": f.w01.hex(), "cable_type": ty["id"], "system": "dc", "voltage": 24, "current_drawn": "20", "basis": "manual", "manual": "50"}),
    )
    .unwrap();
    // At 16 mm² and 22 m: 2 × 1.25 × 1.1965 × 20 A × 22 m / 1000 = 1.32 V, 5.5 % of 24 V, over the 5 %.
    setprop(&mut f.h, "cable", f.w01.hex(), "length", json!("22 m"));
    let over = texts(&checks_of(&mut f.h, "voltdrop-over"));
    assert_eq!(over.len(), 1, "{over:?}");
    assert!(!over[0].contains("25 mm") && !over[0].contains("35 mm"), "{over:?}");
    assert!(over[0].contains("up to 16 mm\u{b2}"), "{over:?}");
    // A shorter run passes at 16 mm², and that is offered.
    setprop(&mut f.h, "cable", f.w01.hex(), "length", json!("18 m"));
    let over = texts(&checks_of(&mut f.h, "voltdrop-over"));
    assert!(over.len() == 1 && over[0].contains("(16 mm\u{b2} would drop"), "{over:?}");
}

#[test]
fn manual_basis_and_refusals() {
    let mut f = fixture();
    let before = f.h.head();
    for bad in ["0", "-3", "NaN", "1e400"] {
        let e = f.h.run("rating", json!({"wire": f.l2.hex(), "basis": "manual", "manual": bad})).unwrap_err();
        assert!(e.contains("6300"), "{bad}: {e}");
    }
    assert_eq!(f.h.head(), before, "nothing written");
    f.h.run("rating", json!({"wire": f.l2.hex(), "basis": "manual", "manual": "3.5 A", "current_drawn": "3"})).unwrap();
    let under = texts(&checks_of(&mut f.h, "rating-under"));
    assert!(under.len() == 1 && under[0].ends_with("carries 3.5 A; -Q01 is 4 A"), "{under:?}");
    assert!(checks_of(&mut f.h, "rating-load-over").is_empty());
}

#[test]
fn too_hot_and_the_range() {
    let mut f = fixture();
    rate_wire_type(&mut f.h);
    f.h.run("rating", json!({"wire": f.l2.hex(), "bundling": "0.80"})).unwrap();
    f.h.run("setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": "25"})).unwrap();
    let r = ratings(&mut f.h, json!({"wire": f.l2.hex()}));
    assert!((r["iz"].as_f64().unwrap() - 21.6).abs() < 1e-9, "{r}");
    for hot in ["70", "75"] {
        f.h.run("setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": hot})).unwrap();
        // Of -K01's two wires: the one before it takes L2's wire as well.
        assert_eq!(checks_of(&mut f.h, "rating-too-hot").len(), 2, "{hot}");
    }
    assert!(f.h.run("setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": "95"})).is_err());
}

#[test]
fn protected_by() {
    let mut f = fixture();
    rate_wire_type(&mut f.h);
    let e = f.h.run("rating", json!({"wire": f.l2.hex(), "protected_by": "-Q09"})).unwrap_err();
    assert!(e.contains("-Q09"), "{e}");
    // `protected_by` stores the device itself, so setprop refuses it too; a dangling one comes only
    // from a file (ecad-electrical's protection tests).
    assert!(f.h.run("setprop", json!({"wire": f.l2.hex(), "key": "protected_by", "value": "-Q09"})).is_err());
    assert!(checks_of(&mut f.h, "rating-device-missing").is_empty());
}

#[test]
fn no_data_no_nagging() {
    let mut f = fixture();
    setprop(&mut f.h, "cable", f.w01.hex(), "cores", json!("H07RN-F 4G1.5"));
    assert!(rating_rows(&mut f.h).is_empty(), "{:?}", texts(&rating_rows(&mut f.h)));
    rate_wire_type(&mut f.h);
    assert!(!rating_rows(&mut f.h).is_empty());
}

#[test]
fn no_table() {
    let mut f = fixture();
    setprop(&mut f.h, "cable", f.w01.hex(), "cores", json!("H07RN-F 4G1.5"));
    f.h.run("rating", json!({"cable": f.w01.hex(), "basis": "table"})).unwrap();
    let rows = texts(&checks_of(&mut f.h, "rating-no-table"));
    assert!(rows.iter().any(|t| t.contains("No rating table chosen")), "{rows:?}");
    let t = f.h.run("ratingtable", json!({"name": "Test (synthetic)", "csv": format!("{SYNTHETIC}ambient,pvc,35,0.50\n")})).unwrap();
    f.h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]})).unwrap();
    f.h.run("rating", json!({"cable": f.w01.hex(), "method": "E", "ambient": 35, "grouped": 3, "system": "ac3"})).unwrap();
    let r = ratings(&mut f.h, json!({"cable": f.w01.hex()}));
    assert!((r["iz"].as_f64().unwrap() - 9.0).abs() < 1e-9, "{r}");
    f.h.run("rating", json!({"cable": f.w01.hex(), "grouped": 4})).unwrap();
    let rows = texts(&checks_of(&mut f.h, "rating-no-table"));
    assert!(rows.iter().any(|t| t.contains("no grouping factor for 4 circuits, E")), "{rows:?}");
}

#[test]
fn import_refuses_whole_and_bad_rows_in_a_file_are_counted() {
    let tmp = tempfile::Builder::new().prefix("ecad-057-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let mut f = fixture();
    let before = f.h.head();
    let e = f.h.run("ratingtable", json!({"name": "Bad", "csv": "capacity,Q,pvc,3,1.5,20\n"})).unwrap_err();
    assert!(e.contains("line 1"), "{e}");
    assert_eq!(f.h.head(), before);
    let path = dir.join("synthetic.csv");
    std::fs::write(&path, SYNTHETIC).unwrap();
    let t = f.h.run("ratingtable", json!({"import": path.to_string_lossy()})).unwrap();
    assert_eq!(t["rows"], json!(5));
    let out = dir.join("out.csv");
    f.h.run("ratingtable", json!({"export": out.to_string_lossy(), "name": "synthetic"})).unwrap();
    let back = dataset::parse_strict(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(back.rows, dataset::parse(SYNTHETIC).rows);
}

#[test]
fn no_values_shipped() {
    assert!(ecad_electrical::styles::ratingtable::CATALOGUE.builtins.is_empty());
    assert!(ecad_electrical::styles::cable::CATALOGUE.builtins.is_empty());
    let h = &mut H::new(1);
    let doc = h.doc();
    assert_eq!(ecad_electrical::styles::ratingtable::chosen(&doc), None);
    // No source file of any ECAD crate, app or tool outside `tests/` holds a table row (every
    // crate, not only this one).
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let mut stack = vec![root];
    let mut scanned = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if !matches!(name, "tests" | "target" | ".git" | "node_slots") {
                    stack.push(p);
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                scanned += 1;
                let text = std::fs::read_to_string(&p).unwrap();
                for kind in ["capacity,", "grouping,", "resistance,", "ambient,"] {
                    let row = text.lines().any(|l| {
                        let t = l.trim_start_matches([' ', '"', '/']);
                        t.starts_with(kind) && t[kind.len()..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
                    });
                    assert!(!row, "{} holds a {kind} row", p.display());
                }
            }
        }
    }
    assert!(scanned > 200, "the scan reached the workspace ({scanned} files)");
}

#[test]
fn two_devices_and_the_bound() {
    let mut f = fixture();
    rate_wire_type(&mut f.h);
    // A second MCB feeding the same net as -Q01's load side.
    let q02 = place(&mut f.h, "mcb1", [80.0, 100.0], "-Q02");
    setprop(&mut f.h, "device", q02.hex(), "rating", json!("C10"));
    setprop(&mut f.h, "device", f.q01.hex(), "rating", json!("C6"));
    wire(&mut f.h, &[(80.0, 95.0), (50.0, 95.0)]);
    let r = ratings(&mut f.h, json!({"wire": f.l2.hex()}));
    assert_eq!(r["device"]["tag"], json!("-Q02"), "{r}");
    let l2 = f.l2.hex();
    assert_eq!(checks_of(&mut f.h, "rating-two-devices").iter().filter(|c| c.to_string().contains(&l2)).count(), 1);
}

#[test]
fn update_map_rechecks_only_what_a_device_protects() {
    let mut f = fixture();
    rate_wire_type(&mut f.h);
    f.h.run("rating", json!({"wire": f.l2.hex(), "bundling": "0.8"})).unwrap();
    let doc = f.h.doc();
    let mut k = circuits::kept::Kept::build(&doc);
    let before = doc.clone();
    setprop(&mut f.h, "device", f.q01.hex(), "rating", json!("C20"));
    let after = f.h.doc();
    let ops: Vec<ecad_model::Op> = f.h.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default());
    let mut touch = circuits::kept::Touch::default();
    touch.collect(&before, &ops);
    touch.collect(&after, &ops);
    let changed = k.update(&after, &touch, None);
    assert_eq!(changed.len(), k.protected_by(f.q01), "{changed:?}");
    assert_eq!(k.retraced, 0);
    // An unrelated op re-checks nothing.
    let mut none = circuits::kept::Touch::default();
    none.collect(&after, &[]);
    assert!(k.update(&after, &none, None).is_empty());
}

// ------------------------------------------------------------------------------- rows field cap

/// A synthetic table padded with a comment line to exactly `len` bytes.
fn padded(len: usize) -> String {
    let mut s = SYNTHETIC.to_string();
    let pad = len - s.len() - 2;
    s.push('#');
    s.push_str(&"x".repeat(pad));
    s.push('\n');
    assert_eq!(s.len(), len);
    s
}

#[test]
fn rows_at_the_cap_are_kept_and_one_over_is_refused_or_ignored() {
    use ecad_electrical::styles::ratingtable;
    use ecad_model::objects::styles::StyleRef;
    let cap = dataset::MAX_BYTES;
    let mut f = fixture();
    // At the cap: written, read back, used.
    let t = f.h.run("ratingtable", json!({"name": "Big (synthetic)", "csv": padded(cap)})).unwrap();
    assert_eq!(t["rows"], json!(5));
    let id = StyleRef::parse(t["id"].as_str().unwrap()).unwrap();
    let doc = f.h.doc();
    // The rows are stored as validated text, trimmed (the last line end goes).
    assert_eq!(ratingtable::rows_text(&doc, &id), padded(cap).trim());
    assert_eq!(ratingtable::read(&doc, &id).data.rows.len(), 5);
    assert!(checks_of(&mut f.h, "style-limits").is_empty());
    // One over: refused, nothing written.
    let head = f.h.head();
    let e = f.h.run("ratingtable", json!({"name": "Big (synthetic)", "csv": padded(cap + 1)})).unwrap_err();
    assert!(e.contains("KiB"), "{e}");
    assert_eq!(f.h.head(), head);
    // One over in a file made elsewhere: the record does not read; the project opens read-only,
    // so the rows are never used.
    let too_long = ecad_model::naming::text::LongText::<{ ecad_model::objects::styles::rating::MAX_ROWS }>::new(&padded(cap + 2));
    assert!(too_long.is_err());
    let doc = f.h.doc();
    let _ = circuits::kept::Kept::build(&doc);
}

// ------------------------------------------------------------------------------- fix round

/// A location box `+CAB1` over the fixture (its devices at x 50–150, y 0–110).
fn cab1(h: &mut H) -> ecad_model::AidId {
    id(&h.run("locationbox", json!({"location": "+CAB1", "corners": [[0, -30], [200, 130]]})).unwrap(), "aid")
}

#[test]
fn a_location_temperature_is_set_by_rating_and_rechecks_only_the_wires_there() {
    let mut f = fixture();
    rate_wire_type(&mut f.h);
    f.h.run("rating", json!({"wire": f.l2.hex(), "bundling": "0.80"})).unwrap();
    let b = cab1(&mut f.h);
    let r = f.h.run("rating", json!({"location": "+CAB1", "temperature": 44})).unwrap();
    assert_eq!(r["boxes"], json!(1), "{r}");
    assert_eq!(f.h.doc().aids()[&b].as_box().and_then(|x| x.panel_temperature), Some(ecad_model::geometry::units::Celsius(44.0)));
    let r = ratings(&mut f.h, json!({"wire": f.l2.hex()}));
    let panel = r["factors"].as_array().unwrap().iter().find(|x| x["name"] == "panel").cloned().unwrap();
    // round2(√(26/40)) = round2(0.8062) = 0.81.
    assert_eq!(panel["factor"], json!(0.81), "{r}");
    assert_eq!(panel["from"], json!("location +CAB1"));
    // Refusals write nothing.
    let head = f.h.head();
    assert!(f.h.run("rating", json!({"location": "+CAB1", "temperature": 95})).is_err());
    assert!(f.h.run("rating", json!({"location": "+NONE", "temperature": 40})).is_err());
    assert_eq!(f.h.head(), head);
    // The change re-checks the wires at +CAB1 only, with no re-trace.
    let before = f.h.doc();
    let mut k = circuits::kept::Kept::build(&before);
    f.h.run("rating", json!({"location": "+CAB1", "temperature": 45})).unwrap();
    let after = f.h.doc();
    let ops: Vec<ecad_model::Op> = f.h.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default());
    let mut touch = circuits::kept::Touch::default();
    touch.collect(&before, &ops);
    touch.collect(&after, &ops);
    assert!(!touch.all_results);
    let changed = k.update(&after, &touch, None);
    // The two wires of -K01: the one before it takes L2's wire as well.
    let there: std::collections::BTreeSet<_> = after.wires().keys().filter(|w| **w != f.core).map(|w| circuits::RatedSubject::Wire(*w)).collect();
    assert!(there.len() == 2 && there.contains(&circuits::RatedSubject::Wire(f.l2)));
    assert_eq!(changed, there);
    assert_eq!(k.retraced, 0);
    // A device's own location reaches its wires only.
    let mut k = circuits::kept::Kept::build(&after);
    setprop(&mut f.h, "device", f.q01.hex(), "location", json!("+CAB2"));
    let later = f.h.doc();
    let ops: Vec<ecad_model::Op> = f.h.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default());
    let mut touch = circuits::kept::Touch::default();
    touch.collect(&after, &ops);
    touch.collect(&later, &ops);
    assert!(!touch.all_results);
    let on_q01: Vec<WireId> = later.connection_points_of(f.q01).flat_map(|(t, _)| later.ends_at(t)).map(|(w, _)| w).collect();
    for s in k.update(&later, &touch, None) {
        assert!(matches!(s, circuits::RatedSubject::Wire(c) if on_q01.contains(&c)), "{s:?}");
    }
    // A box temperature a file holds out of range: a row, not silence.
    let rows = checks_of(&mut f.h, "rating-bad-value");
    assert!(rows.is_empty(), "{rows:?}");
    f.h.cfg(|p| {
        p.ledger.commit(ecad_model::Author::User, "hostile box temperature", {
            let before = p.ledger.document().aids()[&b].clone();
            let mut after = before.as_box().cloned().unwrap();
            after.panel_temperature = Some(ecad_model::geometry::units::Celsius(95.0));
            vec![ecad_model::Op::ModifyAid { id: b, before, after: ecad_model::Aid::Box(after) }]
        })
    })
    .unwrap();
    let rows = texts(&checks_of(&mut f.h, "rating-bad-value"));
    assert!(rows.iter().any(|t| t.contains("+CAB1") && t.contains("95")), "{rows:?}");
}

#[test]
fn near_the_device_rating_the_row_shows_the_extra_digit() {
    let mut f = fixture();
    f.h.run("rating", json!({"wire": f.l2.hex(), "basis": "manual", "manual": "21.5985"})).unwrap();
    setprop(&mut f.h, "device", f.q01.hex(), "rating", json!("C21.6"));
    let under = texts(&checks_of(&mut f.h, "rating-under"));
    assert!(under.len() == 1 && under[0].ends_with("carries 21.60 A; -Q01 is 21.6 A"), "{under:?}");
}

#[test]
fn protected_wires_with_no_rating_data_are_counted() {
    let mut f = fixture();
    // No rating data anywhere: no rows.
    assert!(checks_of(&mut f.h, "rating-no-data").is_empty());
    // The wire of another breaker, on no potential and with nothing typed: it has no wire type.
    let q05 = place(&mut f.h, "mcb1", [250.0, 100.0], "-Q05");
    setprop(&mut f.h, "device", q05.hex(), "rating", json!("4A C"));
    wire(&mut f.h, &[(250.0, 95.0), (290.0, 95.0)]);
    rate_wire_type(&mut f.h);
    let rows = texts(&checks_of(&mut f.h, "rating-no-data"));
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("no rating data"), "{rows:?}");
    // The project stops rating: the count goes.
    f.h.run("wiresize", json!({"wire_type": "Panel wire", "size": "2.5", "amps": null})).unwrap();
    assert!(checks_of(&mut f.h, "rating-no-data").is_empty());
}

#[test]
fn the_trace_bound_is_said_in_words() {
    let mut f = fixture();
    rate_wire_type(&mut f.h);
    let doc = f.h.doc();
    let mut r = circuits::circuit::rating_of(&doc, circuits::RatedSubject::Wire(f.l2));
    r.issues = vec![circuits::Issue::NoDevice(true)];
    let rows = circuits::rows::rows(&doc, &r);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].which().ends_with("trace stopped after 64 nets; set Protected by"), "{}", rows[0].which());
}

#[test]
fn a_strip_fuse_position_protects_its_out_point_only() {
    let mut h = H::new(570);
    let x = place(&mut h, "terminal_block_fuse", [100.0, 100.0], "-X05");
    let doc = h.doc();
    let page = h.first_page();
    let mut points: Vec<(u8, ecad_model::Pt)> = Vec::new();
    for (t, _) in doc.connection_points_of(x) {
        let clamp = ecad_electrical::terminal_strips::terminal_blocks::level_of(&doc, t).1;
        if let Some(at) = ecad_model::connectivity::derive::connection_point_position(&doc, page, t) {
            points.push((clamp, at));
        }
    }
    let label = doc.connection_points_of(x).find_map(|(_, t)| t.label.clone()).unwrap();
    setprop(&mut h, "device", x.hex(), &format!("rating.{label}"), json!("2 A"));
    let at = |c: u8| points.iter().find(|(s, _)| *s == c).map(|(_, p)| *p).unwrap();
    let (i, o) = (at(1), at(2));
    let supply = wire(&mut h, &[(i.x, i.y), (i.x + 40.0, i.y + 40.0)]);
    let load = wire(&mut h, &[(o.x, o.y), (o.x + 40.0, o.y - 40.0)]);
    h.run(
        "rating",
        json!({"many": [{"wire": supply.hex(), "basis": "manual", "manual": "1"}, {"wire": load.hex(), "basis": "manual", "manual": "1"}]}),
    )
    .unwrap();
    let r = ratings(&mut h, json!({"wire": load.hex()}));
    assert_eq!(r["device"]["tag"], json!(format!("-X05:{label}")), "{r}");
    let r = ratings(&mut h, json!({"wire": supply.hex()}));
    assert!(r["device"].is_null(), "the supply side is not protected by the fuse: {r}");
}

/// A stored location is an entry key shown as its code. A box's panel temperature still reaches the
/// wires there after the entry's code is renamed, the row shows the new code, and
/// `rating {location}` takes the new code.
#[test]
fn a_location_temperature_follows_the_entry_when_its_code_is_renamed() {
    let mut f = fixture();
    rate_wire_type(&mut f.h);
    let _ = cab1(&mut f.h);
    f.h.run("rating", json!({"location": "+CAB1", "temperature": 44})).unwrap();
    let panel = |h: &mut H, w: WireId| {
        let r = ratings(h, json!({"wire": w.hex()}));
        r["factors"].as_array().unwrap().iter().find(|x| x["name"] == "panel").cloned().unwrap()
    };
    let before = panel(&mut f.h, f.l2);
    assert_eq!(before["from"], json!("location +CAB1"), "{before}");
    f.h.run("designationedit", json!({"aspect": "location", "tag": "+CAB1", "to": "+CAB9"})).unwrap();
    let after = panel(&mut f.h, f.l2);
    assert_eq!(after["factor"], before["factor"], "{after}");
    assert_eq!(after["from"], json!("location +CAB9"), "{after}");
    let r = f.h.run("rating", json!({"location": "+CAB9", "temperature": 45})).unwrap();
    assert_eq!(r["boxes"], json!(1), "{r}");
    assert_eq!(r["location"], json!("+CAB9"), "{r}");
    assert!(f.h.run("rating", json!({"location": "+CAB1", "temperature": 45})).is_err());
}

/// A second synthetic rating table (made-up numbers; not from any standard).
const T1: &str = "kind,a,b,c,d,e
# made-up values for ECAD tests; not from any standard
capacity,E,pvc,3,1.5,21.0
capacity,E,pvc,3,2.5,29.0
capacity,E,pvc,2,1.5,24.0
grouping,E,2,0.95
grouping,E,4,0.71
resistance,5,0.75,21.0
resistance,5,1.0,16.0
resistance,5,1.5,11.0
";

/// `T1` plus two made-up ambient rows for PVC.
const T1_AMBIENT: &str = "ambient,pvc,36,0.93\nambient,pvc,41,0.84\n";

const EPS: f64 = 1e-6;

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The first number found at one of `paths` (a number, or a string that starts with one).
fn num_at(v: &Value, paths: &[&[&str]]) -> Option<f64> {
    for p in paths {
        let mut x = v;
        for k in *p {
            x = &x[*k];
        }
        if let Some(n) = x.as_f64() {
            return Some(n);
        }
        if let Some(n) = x.as_str().and_then(|t| t.split_whitespace().next()).and_then(|t| t.parse::<f64>().ok()) {
            return Some(n);
        }
    }
    None
}

fn iz(v: &Value) -> f64 {
    num_at(v, &[&["iz"], &["iz", "value"], &["iz", "unrounded"], &["carries"], &["carries", "value"]]).unwrap_or_else(|| panic!("no Iz in {v}"))
}

fn device_in(v: &Value) -> Option<f64> {
    num_at(v, &[&["device", "in"], &["device", "amps"], &["device", "rating"], &["in"]])
}

fn vd_percent(v: &Value) -> Option<f64> {
    num_at(v, &[&["voltdrop", "percent"], &["voltdrop", "pct"], &["volt_drop", "percent"], &["voltdrop", "value"]])
}

fn vd_volts(v: &Value) -> Option<f64> {
    num_at(v, &[&["voltdrop", "volts"], &["voltdrop", "v"], &["volt_drop", "volts"]])
}

/// A factor of the result by name (`panel`, `bundling`, `ambient`, `grouping`).
fn factor(v: &Value, name: &str) -> Value {
    let fs = v["factors"].as_array().cloned().unwrap_or_default();
    fs.into_iter().find(|f| s(&f["name"]) == name).unwrap_or_else(|| panic!("no factor {name} in {v}"))
}

fn fval(v: &Value, name: &str) -> f64 {
    num_at(&factor(v, name), &[&["factor"], &["value"]]).unwrap_or_else(|| panic!("factor {name}: {v}"))
}

/// `ratings` for one subject.
fn rated(h: &mut H, which: Value) -> Value {
    let v = h.run("ratings", which.clone()).unwrap_or_else(|e| panic!("ratings {which}: {e}"));
    for k in ["subjects", "rows", "ratings"] {
        if let Some(first) = v[k].as_array().and_then(|a| a.first()) {
            return first.clone();
        }
    }
    v
}

fn wire_r(h: &mut H, c: WireId) -> Value {
    rated(h, json!({"wire": c.hex()}))
}

fn cable_r(h: &mut H, tag: &str) -> Value {
    rated(h, json!({"cable": tag}))
}

/// Every rating check row of `kind` (text of the rows, for word checks).
fn rows_text(h: &mut H, kind: &str) -> Vec<String> {
    checks_of(h, kind).iter().map(Value::to_string).collect()
}

const KINDS: [&str; 17] = [
    "rating-under",
    "rating-too-hot",
    "rating-load-over",
    "voltdrop-over",
    "rating-bundling-unset",
    "rating-device-missing",
    "rating-no-device",
    "rating-two-devices",
    "rating-device-unread",
    "rating-named-device",
    "rating-no-data",
    "rating-no-table",
    "rating-table-bad-row",
    "rating-table-odd",
    "rating-assumed",
    "rating-no-current",
    "rating-bad-value",
];

fn all_rating_rows(h: &mut H) -> usize {
    let v = h.run("checks", json!({"kinds": KINDS})).unwrap();
    v["checks"].as_array().map_or(0, Vec::len)
}

/// Run a write that must be refused: words, nothing recorded.
fn refused(h: &mut H, cmd: &str, p: Value) -> String {
    let head = h.head();
    let d = h.doc();
    let e = h.run(cmd, p.clone()).err().unwrap_or_else(|| panic!("{cmd} {p} should be refused"));
    assert_eq!(h.head(), head, "{cmd} {p}: nothing recorded");
    assert!(h.doc() == d, "{cmd} {p}: nothing changed");
    assert!(!e.is_empty());
    e
}

fn own_id(v: &Value) -> String {
    ["id", "style"].iter().map(|k| s(&v[*k])).find(|x| !x.is_empty()).unwrap_or_else(|| panic!("no style ID in {v}"))
}

/// The conductor with an end on `component`'s pin `label`.
fn conductor_at(h: &mut H, component: DeviceId, label: &str) -> WireId {
    let d = h.doc();
    let t = d
        .connection_points_of(component)
        .find(|(_, t)| t.label.as_deref() == Some(label) || t.key.as_ref().map(ToString::to_string).as_deref() == Some(label))
        .map(|(i, _)| i)
        .unwrap_or_else(|| panic!("no pin {label}"));
    d.wires().iter().find(|(_, c)| c.ends.contains(&t)).map(|(i, _)| *i).unwrap_or_else(|| panic!("no conductor at {label}"))
}

/// A distribution board's shape, made up: location +CAB1 over the panel; -Q01 (mcb1, pins 1 above, 2
/// below) at (100, 300) rated `4A C`; a wire from -Q01:2 down to lamp -P01:X1; terminal -X01 on it
/// at y 250, so the rated wire (-X01 → -P01) is traced through a terminal. Wire type `Synth power`:
/// 2.5 mm², rated 33 A at 20 °C, conductor 80 °C (all made up).
struct R {
    h: H,
    q01: DeviceId,
    cab: ecad_model::AidId,
    wire: WireId,
    wire_type: String,
}

fn fixture_json(seed: u64) -> R {
    let mut h = H::new(seed);
    let cab: ecad_model::AidId = id(&h.run("locationbox", json!({"location": "+CAB1", "corners": [[20, 150], [400, 420]]})).unwrap(), "aid");
    let q01 = placed(&mut h, "mcb1", 100.0, 300.0);
    h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": "4A C"})).unwrap();
    let lamp = placed(&mut h, "lamp", 100.0, 200.0);
    h.run("wire", json!({"points": pts(&[(100.0, 295.0), (100.0, 205.0)])})).unwrap();
    let x = h.run("place", json!({"symbol": "terminal_block", "at": [100, 250], "tag": "-X01"})).unwrap();
    assert!(x["split"].is_object() || x["joined"] == true, "-X01 lands on the wire: {x}");
    let wire = conductor_at(&mut h, lamp, "X1");
    let wire_type = own_id(
        &h.run(
            "setstyle",
            json!({"catalogue": "wire", "new": true, "name": "Synth power", "fields": {"amps_are": "continuous", "rated_at": 20, "max_temperature": 80}}),
        )
        .unwrap(),
    );
    h.run("wiresize", json!({"wire_type": "Synth power", "size": 2.5, "amps": 33})).unwrap();
    h.run("wiretype", json!({"wire": wire.hex(), "value": wire_type})).unwrap();
    h.run("setprop", json!({"wire": wire.hex(), "key": "size", "value": "2.5"})).unwrap();
    R { h, q01, cab, wire, wire_type }
}

/// A location box's panel temperature: `setprop {aids, key: panel_temperature}`. A value the
/// command refuses (not a number, out of range) is written as a file made
/// elsewhere would carry it, when it is a number.
fn box_temp(h: &mut H, cab: ecad_model::AidId, v: &str) {
    if h.run("setprop", json!({"aids": [cab.hex()], "key": "panel_temperature", "value": v})).is_ok() {
        return;
    }
    let Some(t) = v.trim().parse::<f64>().ok().filter(|t| t.is_finite()) else { return };
    let before = h.doc().aids()[&cab].clone();
    let mut after = before.as_box().cloned().unwrap();
    after.panel_temperature = Some(ecad_model::geometry::units::Celsius(t));
    h.cfg(|p| {
        let op = ecad_model::Op::ModifyAid { id: cab, before, after: ecad_model::Aid::Box(after) };
        p.ledger.commit(ecad_model::Author::User, "a file made elsewhere", vec![op]).unwrap();
    });
}

/// The fixes of the rows of `kind`, in words (`Debug`).
fn fixes(h: &mut H, kind: &str) -> Vec<String> {
    h.cfg(|p| p.checks().rows().filter(|c| c.kind.name() == kind).map(|c| format!("{:?}", c.fix)).collect())
}

fn table(h: &mut H, extra: &str) -> String {
    let v = h.run("ratingtable", json!({"name": "Synthetic T1", "source": "made up for ECAD tests", "csv": format!("{T1}{extra}")})).unwrap();
    let t = own_id(&v);
    h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t})).unwrap();
    t
}

/// A field cable `tag` slashed across a wire from its own MCB (`mcb1` at x, rated `dev_rating`)
/// to a lamp; cable `type` text `type_text`, `length` `len`. Returns the MCB.
fn cable(h: &mut H, x: f64, tag: &str, dev_rating: &str, type_text: &str, len: &str) -> DeviceId {
    let dev = placed(h, "mcb1", x, 120.0);
    h.run("setprop", json!({"device": dev.hex(), "key": "rating", "value": dev_rating})).unwrap();
    placed(h, "lamp", x, 20.0);
    h.run("wire", json!({"points": pts(&[(x, 115.0), (x, 25.0)])})).unwrap();
    let v = h.run("cableslash", json!({"from": [x - 5.0, 70.0], "to": [x + 5.0, 70.0], "tag": tag})).unwrap();
    let c = s(&v["cable"]);
    h.run("setprop", json!({"cable": c, "key": "cores", "value": type_text})).unwrap();
    h.run("setprop", json!({"cable": c, "key": "length", "value": len})).unwrap();
    dev
}

// ---------------------------------------------------------------- Datasheet

/// +CAB1 at 44 °C: k = round2(√((80 − 44)/(80 − 20))) = round2(√0.6) = round2(0.774597) = 0.77.
/// Bundling 0.85 (set here). Iz = 33 × 0.77 × 0.85 = 21.5985 → 21.6 A ≥ 4 A: pass, no row.
/// (Unrounded factors would give 33 × 0.774597 × 0.85 = 21.727 → 21.7: the 21.6 proves the
/// factors are rounded before multiplying.)
#[test]
fn datasheet_basis_worked_example() {
    let R { mut h, cab, wire, .. } = fixture_json(5701);
    box_temp(&mut h, cab, "44");
    let head = h.head();
    h.run("rating", json!({"wire": wire.hex(), "bundling": 0.85})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let r = wire_r(&mut h, wire);
    assert!((fval(&r, "panel") - 0.77).abs() < EPS, "{r}");
    assert!(s(&factor(&r, "panel")).contains("+CAB1"), "the panel factor names its location: {r}");
    assert!((fval(&r, "bundling") - 0.85).abs() < EPS, "{r}");
    assert!((iz(&r) - 21.5985).abs() < 1e-9, "{r}");
    assert!(r.to_string().contains("21.6"), "shown 21.6 A: {r}");
    assert!(!r.to_string().contains("21.7"), "factors rounded before multiplying: {r}");
    assert_eq!(device_in(&r), Some(4.0), "{r}");
    assert!(r.to_string().contains("-Q01") && r.to_string().contains("traced"), "{r}");
    assert!(rows_text(&mut h, "rating-under").is_empty());
}

/// Same wire, -Q01 `25 A`: 21.5985 < 25 → Error `rating-under` "… carries 21.6 A; -Q01 is 25 A";
/// one more error; undo removes the row.
#[test]
fn underrated_wire_is_an_error_with_a_fix_and_undo_clears_it() {
    let R { mut h, q01, cab, wire, .. } = fixture_json(5702);
    box_temp(&mut h, cab, "44");
    h.run("rating", json!({"wire": wire.hex(), "bundling": 0.85})).unwrap();
    h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": "C25"})).unwrap();
    let rows = checks_of(&mut h, "rating-under");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let t = rows[0].to_string();
    assert!(t.contains("carries 21.6 A; -Q01 is 25 A"), "{t}");
    assert!(t.to_lowercase().contains("error"), "an Error: {t}");
    assert!(fixes(&mut h, "rating-under").iter().any(|f| f.contains("ShowRating")), "a fix: {:?}", fixes(&mut h, "rating-under"));
    h.cmdline("u");
    assert!(checks_of(&mut h, "rating-under").is_empty(), "undo: the row goes");
}

/// Display near In: -Q01 `21.6 A`; Iz 21.5985 < 21.6 fails and must not read `21.6 A`
/// against `21.6 A`: within 0.05 A the extra digit shows (`21.60`). -Q01 `21.55 A`: passes.
#[test]
fn rounding_near_the_device_rating_shows_the_extra_digit_and_compares_unrounded() {
    let R { mut h, q01, cab, wire, .. } = fixture_json(5703);
    box_temp(&mut h, cab, "44");
    h.run("rating", json!({"wire": wire.hex(), "bundling": 0.85})).unwrap();
    h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": "C21.6"})).unwrap();
    let rows = rows_text(&mut h, "rating-under");
    assert_eq!(rows.len(), 1, "unrounded 21.5985 < 21.6: {rows:?}");
    assert!(rows[0].contains("21.60 A"), "the extra digit: {rows:?}");
    h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": "C21.55"})).unwrap();
    assert!(rows_text(&mut h, "rating-under").is_empty(), "21.5985 ≥ 21.55");
    assert!(wire_r(&mut h, wire).to_string().contains("21.60"), "within 0.05 A: two decimals");
}

/// Defaults: no location temperature and no project value → 40 °C, `project default`;
/// k = round2(√(40/60)) = round2(0.816497) = 0.82. Bundling not set → × 1.00 and Warning
/// `rating-bundling-unset` (count), never an invented factor. Iz = 33 × 0.82 × 1.00 = 27.06.
#[test]
fn panel_default_is_40_and_missing_bundling_warns_with_one() {
    let R { mut h, wire, .. } = fixture_json(5704);
    let r = wire_r(&mut h, wire);
    assert!((fval(&r, "panel") - 0.82).abs() < EPS, "{r}");
    let p = factor(&r, "panel").to_string();
    assert!(p.contains("40") && p.to_lowercase().contains("project default"), "{p}");
    assert!((fval(&r, "bundling") - 1.0).abs() < EPS, "× 1.00 assumed: {r}");
    assert!((iz(&r) - 27.06).abs() < 1e-9, "{r}");
    let rows = checks_of(&mut h, "rating-bundling-unset");
    assert_eq!(rows.len(), 1, "one count row: {rows:?}");
    assert!(rows[0].to_string().to_lowercase().contains("warning"), "{rows:?}");
    // The project bundling clears it, and is used.
    h.run("setdefault", json!({"key": "rating.bundling", "level": "project", "value": "0.9"})).unwrap();
    assert!(checks_of(&mut h, "rating-bundling-unset").is_empty());
    let r = wire_r(&mut h, wire);
    assert!((iz(&r) - 33.0 * 0.82 * 0.9).abs() < 1e-9, "{r}");
    // The project panel temperature replaces the default.
    h.run("setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": 50})).unwrap();
    // k = round2(√(30/60)) = round2(0.707107) = 0.71.
    assert!((fval(&wire_r(&mut h, wire), "panel") - 0.71).abs() < EPS);
}

/// Cap and limits: 14 °C: √(66/60) = 1.0488 → 1.05 → capped 1.00; Iz = 33 × 1.00 × 0.85
/// = 28.05. 80 °C and 85 °C (θ ≥ θmax): k 0, Error `rating-too-hot`. 95 °C refused (−40 to 90).
#[test]
fn the_datasheet_factor_is_capped_and_too_hot_is_an_error() {
    let R { mut h, cab, wire, .. } = fixture_json(5705);
    h.run("rating", json!({"wire": wire.hex(), "bundling": 0.85})).unwrap();
    box_temp(&mut h, cab, "14");
    let r = wire_r(&mut h, wire);
    assert!((fval(&r, "panel") - 1.0).abs() < EPS, "capped at 1.00: {r}");
    assert!((iz(&r) - 28.05).abs() < 1e-9, "{r}");
    for t in ["80", "85"] {
        box_temp(&mut h, cab, t);
        let rows = rows_text(&mut h, "rating-too-hot");
        assert_eq!(rows.len(), 1, "{t} °C: {rows:?}");
        assert!(rows[0].contains("+CAB1") && rows[0].contains("80 °C"), "{rows:?}");
    }
    // 95 °C is outside −40 to 90: from a file it is not read, and says so.
    box_temp(&mut h, cab, "95");
    assert!(rows_text(&mut h, "rating-too-hot").is_empty(), "95 is not read as a temperature");
    let p = factor(&wire_r(&mut h, wire), "panel").to_string();
    assert!(!p.contains("95"), "an out-of-range location temperature is not used: {p}");
    // A style with θref ≥ θmax is refused when written.
    let e = h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": "Bad", "fields": {"rated_at": 80, "max_temperature": 80}}));
    assert!(e.is_err(), "θref ≥ θmax refused: {e:?}");
}

/// A wire between two locations takes the hotter one.
#[test]
fn a_wire_across_two_locations_takes_the_hotter() {
    let R { mut h, cab, wire, .. } = fixture_json(5706);
    box_temp(&mut h, cab, "44");
    // +CAB2 over the lamp end only (the lamp's X1 is at y 205).
    let cab2: ecad_model::AidId = id(&h.run("locationbox", json!({"location": "+CAB2", "corners": [[60, 160], [140, 230]]})).unwrap(), "aid");
    box_temp(&mut h, cab2, "56");
    // A box only proposes; the lamp, placed inside +CAB1, is moved to +CAB2 by hand.
    let lamp = h.doc().components_tagged("-P01")[0];
    h.run("setlocation", json!({"device": lamp.hex(), "value": "+CAB2"})).unwrap();
    // k = round2(√(24/60)) = round2(0.632456) = 0.63.
    let r = wire_r(&mut h, wire);
    assert!((fval(&r, "panel") - 0.63).abs() < EPS, "the hotter end: {r}");
}

// ---------------------------------------------------------------- Table

/// -W01 `H07RN-F 4G1.5` (no cable type: 1.5 mm², Cu, 70 °C, class 5 assumed), method E, ambient
/// 37 °C, 3 circuits, ac3 (3 loaded). T1 has no ambient rows: computed, θref 30, uncapped:
/// round2(√(33/40)) = round2(0.908295) = 0.91. Grouping 3: next higher row, 4 → 0.71.
/// Iz = 21.0 × 0.91 × 0.71 = 13.5681 → 13.6 A ≥ 4 A.
#[test]
fn table_basis_worked_example_with_computed_ambient() {
    let R { mut h, .. } = fixture_json(5707);
    table(&mut h, "");
    cable(&mut h, 250.0, "-W01", "C4", "H07RN-F 4G1.5", "12 m");
    let head = h.head();
    h.run("rating", json!({"cable": "-W01", "basis": "table", "method": "e", "ambient": 37, "grouped": 3, "system": "ac3"})).unwrap();
    assert_eq!(h.head(), head + 1);
    let r = cable_r(&mut h, "-W01");
    assert!((fval(&r, "ambient") - 0.91).abs() < EPS, "{r}");
    assert!(factor(&r, "ambient").to_string().to_lowercase().contains("computed"), "{r}");
    assert!((fval(&r, "grouping") - 0.71).abs() < EPS, "the next higher count: {r}");
    assert!((iz(&r) - 13.5681).abs() < 1e-9, "{r}");
    assert!(r.to_string().contains("13.6"), "{r}");
    let t = r.to_string();
    assert!(t.contains("Synthetic T1") && t.contains("made up for ECAD tests"), "names the table and its source: {r}");
    assert_eq!(checks_of(&mut h, "rating-assumed").len(), 1, "no cable type: assumed, counted");
    // With made-up ambient rows 36 → 0.93 and 41 → 0.84: 37 °C takes the next higher row, 41.
    // Iz = 21.0 × 0.84 × 0.71 = 12.5244 → 12.5 A.
    table(&mut h, T1_AMBIENT);
    let r = cable_r(&mut h, "-W01");
    assert!((fval(&r, "ambient") - 0.84).abs() < EPS, "{r}");
    assert!((iz(&r) - 12.5244).abs() < 1e-9, "{r}");
    // Above the last row: no result, rating-no-table.
    h.run("rating", json!({"cable": "-W01", "ambient": 45})).unwrap();
    assert_eq!(rows_text(&mut h, "rating-no-table").len(), 1);
    // One circuit: 1.00 without a row. Iz = 21.0 × 0.93 × 1.00 at 36 °C = 19.53.
    h.run("rating", json!({"cable": "-W01", "ambient": 36, "grouped": 1})).unwrap();
    assert!((iz(&cable_r(&mut h, "-W01")) - 19.53).abs() < 1e-9);
}

/// Field default 30 °C: no ambient set → 30 °C `project default`; computed k = 1.00.
/// Grouping 2 → 0.95. Iz = 21.0 × 1.00 × 0.95 = 19.95 → 20.0 A (half up).
#[test]
fn field_ambient_default_is_30() {
    let R { mut h, .. } = fixture_json(5708);
    table(&mut h, "");
    cable(&mut h, 250.0, "-W01", "C4", "H07RN-F 4G1.5", "12 m");
    h.run("rating", json!({"cable": "-W01", "basis": "table", "method": "E", "grouped": 2, "system": "ac3"})).unwrap();
    let r = cable_r(&mut h, "-W01");
    let a = factor(&r, "ambient").to_string();
    assert!(a.contains("30") && a.to_lowercase().contains("project default"), "{a}");
    assert!((fval(&r, "ambient") - 1.0).abs() < EPS);
    assert!((iz(&r) - 19.95).abs() < 1e-9, "{r}");
    assert_eq!(r["iz_shown"], "20 A", "19.95 half up (not 19.9): {r}");
}

/// No table chosen → "No rating table chosen" with Choose a table; 2.5 mm² ac1 (2
/// loaded) has no row → names the missing key; 5 circuits → no grouping factor; class 2 → no
/// resistance, no volt drop.
#[test]
fn missing_table_data_says_what_is_missing() {
    let R { mut h, .. } = fixture_json(5709);
    cable(&mut h, 250.0, "-W01", "C4", "H07RN-F 4G1.5", "12 m");
    h.run("rating", json!({"cable": "-W01", "basis": "table", "method": "E", "grouped": 2})).unwrap();
    let rows = rows_text(&mut h, "rating-no-table");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("No rating table chosen"), "{rows:?}");
    assert!(fixes(&mut h, "rating-no-table").iter().any(|f| f.contains("ChooseRatingTable")), "Choose a table");
    table(&mut h, "");
    let w01 = s(&cable_r(&mut h, "-W01")["subject"]["id"]);
    h.run("setprop", json!({"cable": w01.clone(), "key": "cores", "value": "H07RN-F 3G2.5"})).unwrap();
    h.run("rating", json!({"cable": "-W01", "system": "ac1", "voltage": 230})).unwrap();
    let rows = rows_text(&mut h, "rating-no-table");
    assert!(rows.iter().any(|r| r.contains("no capacity for 2.5 mm², E, pvc, 2 loaded")), "{rows:?}");
    h.run("setprop", json!({"cable": w01, "key": "cores", "value": "H07RN-F 4G1.5"})).unwrap();
    h.run("rating", json!({"cable": "-W01", "system": "ac3", "voltage": 400, "grouped": 5})).unwrap();
    let rows = rows_text(&mut h, "rating-no-table");
    assert!(rows.iter().any(|r| r.contains("no grouping factor for 5 circuits, E")), "{rows:?}");
    // A cable type with class 2: no resistance row → no volt drop.
    let ct = own_id(
        &h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Synth class 2", "fields": {"size": 1.5, "conductor_class": "2"}}))
            .unwrap(),
    );
    h.run("rating", json!({"cable": "-W01", "grouped": 2, "cable_type": ct})).unwrap();
    let rows = rows_text(&mut h, "rating-no-table");
    assert!(rows.iter().any(|r| r.contains("no resistance for 1.5 mm², class 2")), "{rows:?}");
    assert_eq!(vd_percent(&cable_r(&mut h, "-W01")), None);
}

/// The Table basis on a panel wire uses B1 only: T1 has no B1 rows → no result.
#[test]
fn a_panel_wire_on_the_table_basis_uses_b1_only() {
    let R { mut h, wire, .. } = fixture_json(5710);
    table(&mut h, "");
    // Two loaded conductors: a line of a single-phase supply.
    h.run("potential", json!({"wire": wire.hex(), "value": "L1"})).unwrap();
    h.run("setdefault", json!({"key": "wiring.incoming_supply", "value": "230 V 1~ 50 Hz"})).unwrap();
    h.run("rating", json!({"wire": wire.hex(), "basis": "table"})).unwrap();
    let rows = rows_text(&mut h, "rating-no-table");
    assert!(rows.iter().any(|r| r.contains("B1")), "never a field method on a panel wire: {rows:?}");
    // With a made-up B1 row: 2.5 mm², 2 loaded, 30.0 A; panel 40 °C default on pvc (computed with
    // θref 30 for a table): the wire's type is 80 °C, not 70/90: looked up as insulation `80`.
    table(&mut h, "capacity,B1,80,2,2.5,30.0\n");
    let r = wire_r(&mut h, wire);
    // k_panel = round2(√((80 − 40)/(80 − 30))) = round2(√0.8) = round2(0.894427) = 0.89; bundling
    // unset 1.00. Iz = 30.0 × 0.89 × 1.00 = 26.7.
    assert!((iz(&r) - 26.7).abs() < 1e-9, "{r}");
}

// ---------------------------------------------------------------- Manual

#[test]
fn manual_basis_and_its_hostile_values() {
    let R { mut h, q01, wire, .. } = fixture_json(5711);
    h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": "C16"})).unwrap();
    h.run("rating", json!({"wire": wire.hex(), "basis": "manual", "manual": "10 A"})).unwrap();
    let r = wire_r(&mut h, wire);
    assert!((iz(&r) - 10.0).abs() < EPS);
    assert_eq!(r["basis"], "manual", "{r}");
    let rows = rows_text(&mut h, "rating-under");
    assert!(rows.len() == 1 && rows[0].contains("carries 10") && rows[0].contains("-Q01 is 16 A"), "{rows:?}");
    for bad in ["0", "-3", "NaN", "1e400", "inf", "6301", "6300.0001", "10 kA", "", "ten", "3.2.1 A"] {
        let e = refused(&mut h, "rating", json!({"wire": wire.hex(), "manual": bad}));
        assert!(e.contains("6300") || e.contains("manual"), "{bad}: names the key or range: {e}");
    }
    h.run("rating", json!({"wire": wire.hex(), "manual": "3,2 A"})).expect("a decimal comma is read");
    assert!((iz(&wire_r(&mut h, wire)) - 3.2).abs() < EPS);
    h.run("rating", json!({"wire": wire.hex(), "manual": "6300"})).expect("the upper bound is allowed");
    // null clears; absent keys are untouched.
    h.run("rating", json!({"wire": wire.hex(), "manual": null})).unwrap();
    let d = h.doc();
    assert!(d.wires().get(&wire).is_some_and(|c| c.rating.manual.is_none()));
    assert!(d.wires().get(&wire).is_some_and(|c| c.rating.basis == Some(ecad_model::objects::wire::Basis::Manual)));
}

/// Manual Iz 3.5, -Q01 4 A, load 3 → `rating-under` only (3 ≤ 4: no load-over).
/// Then load 5 > 4 → `rating-load-over` too.
#[test]
fn ib_in_iz_at_once() {
    let R { mut h, wire, .. } = fixture_json(5712);
    h.run("rating", json!({"wire": wire.hex(), "basis": "manual", "manual": 3.5, "current_drawn": "3 A"})).unwrap();
    assert_eq!(checks_of(&mut h, "rating-under").len(), 1);
    assert!(checks_of(&mut h, "rating-load-over").is_empty());
    h.run("rating", json!({"wire": wire.hex(), "current_drawn": 5})).unwrap();
    let rows = rows_text(&mut h, "rating-load-over");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("5 A") && rows[0].contains("-Q01") && rows[0].contains("4 A"), "{rows:?}");
}

// ---------------------------------------------------------------- volt drop

/// -W01 on T1 as t01, L 12 m, ac3, 400 V, θmax 70, no load → I = In = 4 A.
/// R70 = 11.0 × (1 + 0.00393 × 50) = 11.0 × 1.1965 = 13.1615; mV/A/m = √3 × 13.1615 = 22.79640;
/// ΔU = 22.79640 × 4 × 12 / 1000 = 1.094227 V; % = 0.273557 → 0.3 %, `at 4 A, -Q01 rating`.
/// Load 3 A (typed): ΔU = 0.820670 V = 0.205168 % → 0.2 %, `at 3 A, typed`.
/// 2 m at 1 A: ΔU = 0.0455928 V = 0.011398 % → shown to 0.01 %: 0.01 %.
#[test]
fn volt_drop_worked_example_and_the_current_it_uses() {
    let R { mut h, .. } = fixture_json(5713);
    table(&mut h, "");
    cable(&mut h, 250.0, "-W01", "C4", "H07RN-F 4G1.5", "12 m");
    h.run("rating", json!({"cable": "-W01", "basis": "table", "method": "E", "ambient": 37, "grouped": 3, "system": "ac3", "voltage": 400})).unwrap();
    let mv = 3f64.sqrt() * 11.0 * (1.0 + 0.00393 * 50.0);
    let r = cable_r(&mut h, "-W01");
    let want = mv * 4.0 * 12.0 / 1000.0;
    assert!((vd_volts(&r).unwrap_or(f64::NAN) - want).abs() < 1e-6, "{want} V: {r}");
    assert!((vd_percent(&r).unwrap_or(f64::NAN) - 100.0 * want / 400.0).abs() < 1e-6, "{r}");
    let t = r.to_string();
    let dev = s(&r["device"]["tag"]);
    assert!(t.contains("0.3 %") && r["voltdrop"]["amps"] == 4.0 && s(&r["voltdrop"]["why"]).contains(&dev), "at 4 A, the device's rating: {r}");
    h.run("rating", json!({"cable": "-W01", "current_drawn": "3 A"})).unwrap();
    let t = cable_r(&mut h, "-W01").to_string();
    assert!(t.contains("0.2 %") && t.contains("\"amps\":3.0") && t.contains("typed"), "at 3 A, typed: {t}");
    let w01 = s(&cable_r(&mut h, "-W01")["subject"]["id"]);
    h.run("setprop", json!({"cable": w01.clone(), "key": "length", "value": "2 m"})).unwrap();
    h.run("rating", json!({"cable": "-W01", "current_drawn": 1})).unwrap();
    assert!(cable_r(&mut h, "-W01").to_string().contains("0.01 %"), "below 0.1 %: two decimals");
    assert!(checks_of(&mut h, "voltdrop-over").is_empty());
    // Length in millimetres: 12 000 mm = 12 m.
    h.run("setprop", json!({"cable": w01, "key": "length", "value": "12000 mm"})).unwrap();
    h.run("rating", json!({"cable": "-W01", "current_drawn": null})).unwrap();
    assert!((vd_volts(&cable_r(&mut h, "-W01")).unwrap_or(f64::NAN) - want).abs() < 1e-6);
}

/// -W12, made-up cable type 0.75 mm² class 5, 70 °C; dc, 24 V, 60 m, load 0.5 A, no device.
/// R70 = 21.0 × 1.1965 = 25.1265; × 2 = 50.253; ΔU = 50.253 × 0.5 × 60 / 1000 = 1.50759 V
/// = 6.281625 % → 6.3 % > 5 %: Warning. Next size 1.0 mm²: 16.0 × 1.1965 × 2 = 38.288;
/// × 0.5 × 60 / 1000 = 1.14864 V = 4.786 % → 4.8 %. vd_limit 7 → the row goes.
#[test]
fn volt_drop_over_the_limit_names_the_next_size() {
    let R { mut h, .. } = fixture_json(5714);
    table(&mut h, "");
    let ct = own_id(
        &h.run(
            "setstyle",
            json!({"catalogue": "cable", "new": true, "name": "Synth sensor 0.75", "fields": {"size": 0.75, "conductor_class": "5", "max_temperature": 70}}),
        )
        .unwrap(),
    );
    placed(&mut h, "lamp", 300.0, 20.0);
    h.run("wire", json!({"points": pts(&[(300.0, 110.0), (300.0, 25.0)])})).unwrap();
    let v = h.run("cableslash", json!({"from": [295, 70], "to": [305, 70], "tag": "-W12"})).unwrap();
    let c = s(&v["cable"]);
    h.run("setprop", json!({"cable": c, "key": "length", "value": "60 m"})).unwrap();
    h.run("rating", json!({"cable": "-W12", "cable_type": ct, "system": "dc", "voltage": 24, "current_drawn": 0.5, "basis": "manual", "manual": 10}))
        .unwrap();
    let r = cable_r(&mut h, "-W12");
    assert!((vd_volts(&r).unwrap_or(f64::NAN) - 1.50759).abs() < 1e-5, "{r}");
    let rows = rows_text(&mut h, "voltdrop-over");
    assert_eq!(rows.len(), 1, "Manual still shows the volt drop: {rows:?}");
    assert!(rows[0].contains("-W12 drops 6.3 % at 0.5 A; limit 5 % (1") && rows[0].contains(" mm² would drop 4.8 %)"), "{rows:?}");
    assert!(rows[0].contains("this cable only") || rows[0].to_lowercase().contains("warning"), "{rows:?}");
    h.run("rating", json!({"cable": "-W12", "vd_limit": 7})).unwrap();
    assert!(checks_of(&mut h, "voltdrop-over").is_empty());
    for bad in [json!(0.4), json!(21), json!("x"), json!("NaN")] {
        refused(&mut h, "rating", json!({"cable": "-W12", "vd_limit": bad}));
    }
    // Above 16 mm²: not computed.
    let big = own_id(&h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Synth 25", "fields": {"size": 25}})).unwrap());
    h.run("rating", json!({"cable": "-W12", "cable_type": big})).unwrap();
    let r = cable_r(&mut h, "-W12");
    let why = format!("{r} {:?}", rows_text(&mut h, "rating-no-table"));
    assert!(why.contains("volt drop needs reactance") && why.contains("not computed"), "{why}");
    assert_eq!(vd_percent(&r), None);
}

/// No load and no device: no volt drop, Note `rating-no-current` (count).
#[test]
fn no_current_no_volt_drop() {
    let R { mut h, .. } = fixture_json(5715);
    table(&mut h, "");
    placed(&mut h, "lamp", 300.0, 20.0);
    h.run("wire", json!({"points": pts(&[(300.0, 110.0), (300.0, 25.0)])})).unwrap();
    let v = h.run("cableslash", json!({"from": [295, 70], "to": [305, 70], "tag": "-W20"})).unwrap();
    let c = s(&v["cable"]);
    h.run("setprop", json!({"cable": c, "key": "cores", "value": "4G1.5"})).unwrap();
    h.run("setprop", json!({"cable": c, "key": "length", "value": "10 m"})).unwrap();
    assert_eq!(checks_of(&mut h, "rating-no-current").len(), 1);
    assert_eq!(vd_percent(&cable_r(&mut h, "-W20")), None);
}

// ---------------------------------------------------------------- device rating reader

#[test]
fn device_rating_text_is_read_or_reported_unread() {
    let R { mut h, q01, wire, .. } = fixture_json(5716);
    h.run("rating", json!({"wire": wire.hex(), "bundling": 0.85})).unwrap();
    // Longer than a rating note (64 characters) is refused on write.
    assert!(h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": "9".repeat(10_000)})).is_err());
    assert!(h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": "x".repeat(65)})).is_err());
    // The MCB's text is read into its typed fields (In read from them), or kept as a note (no In: the
    // unread row); ambiguous or wrong text is refused, the rating unchanged.
    let cases: Vec<(&str, Option<Option<f64>>)> = vec![
        ("4A C", Some(Some(4.0))),
        ("C16", Some(Some(16.0))),
        ("B6", Some(Some(6.0))),
        ("curve D, 2 a", Some(Some(2.0))),
        ("C6300", Some(Some(6300.0))),
        ("see datasheet", Some(None)),
        ("16", None),
        ("K", None),
        ("13A C 30mA", None),
        ("6.3 A T", None),
        ("C0", None),
        ("C6301", None),
    ];
    for (text, want) in cases {
        let set = h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": text}));
        let Some(want) = want else {
            assert!(set.is_err(), "{text}: refused");
            continue;
        };
        set.unwrap();
        let r = wire_r(&mut h, wire);
        let unread = checks_of(&mut h, "rating-device-unread");
        match want {
            Some(a) => {
                assert_eq!(device_in(&r), Some(a), "{text:.20}: {r}");
                assert!(unread.is_empty(), "{text:.20}: {unread:?}");
            }
            None => {
                assert_eq!(unread.len(), 1, "{text:.20}: once per device: {unread:?}");
                assert!(device_in(&r).is_none(), "{text:.20}: {r}");
            }
        }
    }
    let t = rows_text(&mut h, "rating-device-unread");
    assert!(t[0].contains("-Q01's rating 'see datasheet' has no rated current"), "{t:?}");
}

/// Fuse bank position: `protected_by "-F01:3"` with `rating.3 "2 A"` → In 2 A.
#[test]
fn protected_by_a_fuse_of_a_bank_and_by_hand() {
    let R { mut h, wire, .. } = fixture_json(5717);
    let f01 = placed(&mut h, "fusebank4", 300.0, 300.0);
    h.run("setprop", json!({"device": f01.hex(), "key": "tag", "value": "-F01"})).ok();
    let tag = crate::plc::contracts::tag(&mut h, f01);
    h.run("setprop", json!({"device": f01.hex(), "key": "rating.3", "value": "2 A"})).unwrap();
    let head = h.head();
    h.run("rating", json!({"wire": wire.hex(), "protected_by": format!("{tag}:3")})).unwrap();
    assert_eq!(h.head(), head + 1);
    let r = wire_r(&mut h, wire);
    assert_eq!(device_in(&r), Some(2.0), "{r}");
    assert!(r.to_string().contains("named"), "found by hand: {r}");
    // Naming nothing is refused by `rating` and by setprop (the device itself is stored; a dangling
    // one comes only from a file, ecad-electrical's protection tests).
    let e = refused(&mut h, "rating", json!({"wire": wire.hex(), "protected_by": "-Q09"}));
    assert!(e.contains("-Q09"), "{e}");
    refused(&mut h, "setprop", json!({"wire": wire.hex(), "key": "protected_by", "value": "-Q09"}));
    // A non-protective device named by hand: a coil has no protective rating (its AC-3 current is
    // a switching rating), so `rating` refuses it, and so does setprop.
    let k01 = placed(&mut h, "coil", 340.0, 300.0);
    h.run("setprop", json!({"device": k01.hex(), "key": "rating", "value": "AC-3 3 A"})).unwrap();
    let k = crate::plc::contracts::tag(&mut h, k01);
    let e = refused(&mut h, "rating", json!({"wire": wire.hex(), "protected_by": k}));
    assert!(e.contains("no rated current"), "{e}");
    let e = refused(&mut h, "setprop", json!({"wire": wire.hex(), "key": "protected_by", "value": k}));
    assert!(e.contains("no rated current"), "{e}");
    assert_eq!(device_in(&wire_r(&mut h, wire)), Some(2.0), "the fuse found by hand stays");
}

/// A fuse terminal of a strip whose label is no number (`-X01:F2`): named by hand, it gives its own rating, and it is
/// the same terminal once it is labelled again. Taken away, nothing names it.
#[test]
fn protected_by_a_fuse_terminal_follows_its_terminal() {
    let R { mut h, wire, .. } = fixture_json(5718);
    for x in [410.0, 420.0] {
        h.wire_pp(&[(x, 300.0), (x, 340.0)]).unwrap();
    }
    let made = h.run("terminalblocks", json!({"type": "FUSE", "level": "1", "from": [400, 320], "to": [430, 320]})).unwrap();
    let strip: DeviceId = serde_json::from_value(made["strip"].clone()).unwrap();
    let point = made["connection_points"][1]["connection_point"].clone();
    h.run("terminalblocklabel", json!({"connection_point": point, "position": "F2"})).unwrap();
    h.run("setprop", json!({"device": strip.hex(), "key": "rating.F2", "value": "4 A"})).unwrap();
    let tag = crate::plc::contracts::tag(&mut h, strip);
    h.run("rating", json!({"wire": wire.hex(), "protected_by": format!("{tag}:F2")})).unwrap();
    assert_eq!(device_in(&wire_r(&mut h, wire)), Some(4.0));

    h.run("terminalblocklabel", json!({"connection_point": point, "position": "F7"})).unwrap();
    let r = wire_r(&mut h, wire);
    assert!(device_in(&r) == Some(4.0) && r.to_string().contains(&format!("{tag}:F7")), "{r}");

    let e = refused(&mut h, "rating", json!({"wire": wire.hex(), "protected_by": format!("{tag}:F2")}));
    assert!(e.contains(":F2"), "{e}");
    let block: ecad_model::ConnectionPointId = serde_json::from_value(point.clone()).unwrap();
    let doc = h.doc();
    let drawn = doc.representations_showing(block).next().unwrap().1;
    let item = h.cfg(|p| p.pages[&drawn.page].map.item(drawn.items[0]).unwrap().hex());
    h.run("erase", json!({"handles": [item]})).unwrap();
    assert_eq!(h.doc().wires()[&wire].protected_by, None);
}

// ---------------------------------------------------------------- trace

/// Line side, RCD crossed, two devices at one depth.
#[test]
fn trace_line_side_rcd_and_two_devices() {
    let R { mut h, wire_type, .. } = fixture_json(5718);
    // Line side of -Q01: -Q00 above feeds it; a wire -Q00:2 → -Q01:1 is protected by -Q00.
    let q00 = placed(&mut h, "mcb1", 100.0, 370.0);
    h.run("setprop", json!({"device": q00.hex(), "key": "rating", "value": "C10"})).unwrap();
    let w = id::<WireId>(&h.run("wire", json!({"points": pts(&[(100.0, 365.0), (100.0, 310.0)])})).unwrap(), "wire");
    h.run("wiretype", json!({"wire": w.hex(), "value": wire_type})).unwrap();
    let r = wire_r(&mut h, w);
    assert_eq!(device_in(&r), Some(10.0), "line side of -Q01: its feeder, not -Q01: {r}");
    // RCD -Q10 between -Q02 (6 A) and a lamp: crossed by pole.
    let q02 = placed(&mut h, "mcb1", 200.0, 340.0);
    h.run("setprop", json!({"device": q02.hex(), "key": "rating", "value": "C6"})).unwrap();
    placed(&mut h, "rcd2", 200.0, 290.0);
    let lamp = placed(&mut h, "lamp", 200.0, 220.0);
    h.run("wire", json!({"points": pts(&[(200.0, 335.0), (200.0, 300.0)])})).unwrap();
    h.run("wire", json!({"points": pts(&[(200.0, 280.0), (200.0, 225.0)])})).unwrap();
    let w2 = conductor_at(&mut h, lamp, "X1");
    h.run("wiretype", json!({"wire": w2.hex(), "value": wire_type})).unwrap();
    h.run("setprop", json!({"wire": w2.hex(), "key": "size", "value": "2.5"})).unwrap();
    let r = wire_r(&mut h, w2);
    assert_eq!(device_in(&r), Some(6.0), "the RCD is crossed: {r}");
    // Two MCBs on one net: -Q03 6 A and -Q04 10 A, both load sides joined.
    let q03 = placed(&mut h, "mcb1", 300.0, 350.0);
    let q04 = placed(&mut h, "mcb1", 340.0, 350.0);
    h.run("setprop", json!({"device": q03.hex(), "key": "rating", "value": "C6"})).unwrap();
    h.run("setprop", json!({"device": q04.hex(), "key": "rating", "value": "C10"})).unwrap();
    let w3 = id::<WireId>(&h.run("wire", json!({"points": pts(&[(300.0, 345.0), (300.0, 300.0), (340.0, 300.0), (340.0, 345.0)])})).unwrap(), "wire");
    h.run("wiretype", json!({"wire": w3.hex(), "value": wire_type})).unwrap();
    let r = wire_r(&mut h, w3);
    assert_eq!(device_in(&r), Some(10.0), "the largest In: {r}");
    let rows = rows_text(&mut h, "rating-two-devices");
    let (t3, t4) = (crate::plc::contracts::tag(&mut h, q03), crate::plc::contracts::tag(&mut h, q04));
    assert!(rows.iter().any(|x| x.contains(&t3) && x.contains(&t4) && x.contains(&format!("10 A ({t4}) used"))), "{rows:?}");
}

/// A chain of 70 terminals: the trace stops after 64 nets, says so, never hangs.
#[test]
#[ignore = "slow: places 75 contacts and 80 wires (about 25 s in a debug build)"]
fn a_long_chain_stops_after_64_nets() {
    // Five columns of 15 NO contacts (13 above, 14 below; each a pass-through between two nets),
    // joined in a snake: 75 contacts, 76 nets from -Q01 to the lamp. (Terminals and mated
    // connector pins keep one net, so they do not make a long trace.)
    let mut h = H::new(5719);
    let q = placed(&mut h, "mcb1", 10.0, 430.0);
    h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "C4"})).unwrap();
    let lamp = placed(&mut h, "lamp", 130.0, -20.0);
    let xs = [10.0, 40.0, 70.0, 100.0, 130.0];
    for x in xs {
        for j in 0..15 {
            h.run("place", json!({"symbol": "no", "at": [x, 40.0 + 25.0 * f64::from(j)]})).unwrap();
        }
        for j in 0..14 {
            let y = 40.0 + 25.0 * f64::from(j);
            h.run("wire", json!({"points": pts(&[(x, y + 5.0), (x, y + 20.0)])})).unwrap();
        }
    }
    h.run("wire", json!({"points": pts(&[(10.0, 425.0), (10.0, 395.0)])})).unwrap();
    for (i, pair) in xs.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let (y, y2) = if i % 2 == 0 { (35.0, 20.0) } else { (395.0, 410.0) };
        h.run("wire", json!({"points": pts(&[(a, y), (a, y2), (b, y2), (b, y)])})).unwrap();
    }
    h.run("wire", json!({"points": pts(&[(130.0, 35.0), (130.0, -15.0)])})).unwrap();
    let w = conductor_at(&mut h, lamp, "X1");
    h.run("rating", json!({"wire": w.hex(), "basis": "manual", "manual": 10})).unwrap();
    let r = wire_r(&mut h, w);
    let rows = rows_text(&mut h, "rating-no-device");
    assert!(rows.iter().any(|x| x.contains("trace stopped after 64 nets; set Protected by")), "{rows:?} {r}");
    // Named by hand, -Q01 wins over the stopped trace.
    let qt = crate::plc::contracts::tag(&mut h, q);
    h.run("rating", json!({"wire": w.hex(), "protected_by": qt})).unwrap();
    assert_eq!(device_in(&wire_r(&mut h, w)), Some(4.0));
}

// ---------------------------------------------------------------- no nagging

#[test]
fn no_rating_data_no_rows_then_rows_only_for_rated_wires() {
    let mut h = H::new(5720);
    let q = placed(&mut h, "mcb1", 100.0, 300.0);
    h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "C4"})).unwrap();
    let l1 = placed(&mut h, "lamp", 100.0, 200.0);
    h.run("wire", json!({"points": pts(&[(100.0, 295.0), (100.0, 205.0)])})).unwrap();
    let q2 = placed(&mut h, "mcb1", 200.0, 300.0);
    h.run("setprop", json!({"device": q2.hex(), "key": "rating", "value": "C4"})).unwrap();
    placed(&mut h, "lamp", 200.0, 200.0);
    h.run("wire", json!({"points": pts(&[(200.0, 295.0), (200.0, 205.0)])})).unwrap();
    assert_eq!(all_rating_rows(&mut h), 0, "no rating data anywhere: no rows (no nagging)");
    let fields = json!({"amps_are": "continuous", "rated_at": 30, "max_temperature": 70});
    let cat = own_id(&h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": "Synth rated", "fields": fields})).unwrap());
    h.run("wiresize", json!({"wire_type": "Synth rated", "size": "1", "amps": 2})).unwrap();
    let w = conductor_at(&mut h, l1, "X1");
    h.run("wiretype", json!({"wire": w.hex(), "value": cat})).unwrap();
    h.run("setprop", json!({"wire": w.hex(), "key": "size", "value": "1"})).unwrap();
    // Rated 2 A × k(40 °C, 30/70) — whatever the factor, ≤ 2 A < 4 A: under.
    assert_eq!(checks_of(&mut h, "rating-under").len(), 1);
    let nd = rows_text(&mut h, "rating-no-data");
    assert_eq!(nd.len(), 1, "one count row for the other protected wire: {nd:?}");
    assert!(nd[0].contains('1'), "{nd:?}");
}

// ---------------------------------------------------------------- rating tables

#[test]
fn import_refuses_the_whole_file_listing_bad_lines() {
    let mut h = H::new(5721);
    let mut many = String::from("kind,a,b,c,d,e\n");
    for i in 0..4001 {
        many.push_str(&format!("resistance,5,{}.5,1.0\n", i % 900 + 1));
    }
    let huge = format!("# {}\n", "x".repeat(300 * 1024));
    let cases = [
        ("capacity,Q,pvc,3,1.5,21.0\n", "line"),
        ("grouping,E,3,x\n", "line"),
        ("capacity,E,pvc,3,1.5,21.0\ncapacity,E,pvc,3,1.5,22.0\n", "repeats capacity E pvc 3 1.5"),
        ("capacity,E,pvc,4,1.5,21.0\n", "line"),
        ("capacity,E,pvc,3,1.5,0\n", "line"),
        ("capacity,E,pvc,3,1.5,6301\n", "line"),
        ("grouping,E,101,0.5\n", "line"),
        ("grouping,E,3,2.01\n", "line"),
        ("ambient,pvc,91,0.5\n", "line"),
        ("ambient,glass,40,0.5\n", "line"),
        ("resistance,3,1.5,10\n", "line"),
        ("resistance,5,1.5,NaN\n", "line"),
        ("capacity,E,pvc,3,1.5,1e400\n", "line"),
        ("mystery,1,2,3\n", "line"),
        (many.as_str(), ""),
        (huge.as_str(), ""),
    ];
    for (csv, words) in cases {
        let e = refused(
            &mut h,
            "ratingtable",
            json!({"name": "Bad", "source": "made up", "csv": format!("kind,a,b,c,d,e\ncapacity,E,pvc,3,2.5,29.0\n{csv}")}),
        );
        assert!(e.contains(words), "{csv:.40}: {e}");
    }
    // At most the first 10 bad lines are listed.
    let bad: String = (0..20).map(|i| format!("capacity,Q,pvc,3,{}.5,1\n", i + 1)).collect();
    let e = refused(&mut h, "ratingtable", json!({"name": "Bad", "source": "x", "csv": bad}));
    assert!(e.matches("line").count() <= 11, "{e}");
    // Case-insensitive methods, comments, header and blank lines are fine.
    h.run("ratingtable", json!({"name": "Ok", "source": "made up", "csv": "kind,x\n# c\n\ncapacity,e,PVC,3,1.5,21.0\n"})).unwrap();
}

#[test]
fn odd_tables_and_bad_rows_in_a_file_are_info_rows() {
    let mut h = H::new(5722);
    let v =
        h.run("ratingtable", json!({"name": "Odd", "source": "made up", "csv": "capacity,E,pvc,3,1.5,21.0\ncapacity,E,pvc,3,2.5,18.0\n"})).unwrap();
    let t = own_id(&v);
    h.run("setdefault", json!({"key": "rating.table", "level": "project", "value": t.clone()})).unwrap();
    let rows = rows_text(&mut h, "rating-table-odd");
    assert!(rows.iter().any(|r| r.contains("capacity at 2.5 mm² is below 1.5 mm² (E, pvc, 3)")), "{rows:?}");
    // Bad rows in a file made elsewhere: written straight into the style field.
    let r = h.run(
        "setstyle",
        json!({"catalogue": "ratingtable", "id": t, "fields": {"rows": "capacity,E,pvc,3,1.5,21.0\ngrouping,E,3,x\ncapacity,Q,pvc,3,1.5,1\nresistance,5,1.5,11.0\n"}}),
    );
    if r.is_ok() {
        let rows = rows_text(&mut h, "rating-table-bad-row");
        assert!(rows.len() == 1 && rows[0].contains("2 rows not read") && rows[0].contains("line 2"), "{rows:?}");
    }
}

#[test]
fn export_then_import_gives_the_same_rows_and_import_writes_one_style() {
    let mut h = H::new(5723);
    let dir = std::env::temp_dir().join(format!("t057 Tabellen ä {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("synthetic in.csv");
    std::fs::write(&a, format!("{T1}{T1_AMBIENT}").replace('\n', "\r\n")).unwrap();
    let head = h.head();
    h.run("ratingtable", json!({"name": "Synthetic T1", "source": "made up", "import": a.display().to_string()})).unwrap();
    assert_eq!(h.head(), head + 1, "one SetStyle");
    let b = dir.join("synthetic out.csv");
    h.run("ratingtable", json!({"name": "Synthetic T1", "export": b.display().to_string()})).unwrap();
    let out = std::fs::read_to_string(&b).unwrap();
    h.run("ratingtable", json!({"name": "Synthetic T2", "source": "made up", "import": b.display().to_string()})).unwrap();
    let rows = |h: &mut H, n: &str| -> Value {
        let v = h.run("styles", json!({"catalogue": "ratingtable"})).unwrap();
        let list = v.as_array().cloned().or_else(|| v["styles"].as_array().cloned()).unwrap_or_default();
        list.into_iter().find(|r| s(&r["name"]) == n).map(|r| r["fields"]["rows"].clone()).unwrap_or(Value::Null)
    };
    assert_eq!(rows(&mut h, "Synthetic T1"), rows(&mut h, "Synthetic T2"), "round trip: {out}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No built-in tables, `rating.table` none, and no source file outside `tests/`
/// carries a rating row.
#[test]
fn no_table_values_are_shipped() {
    let mut h = H::new(5724);
    let v = h.run("styles", json!({"catalogue": "ratingtable"})).unwrap();
    let list = v.as_array().cloned().or_else(|| v["styles"].as_array().cloned()).unwrap_or_default();
    assert!(list.is_empty(), "no built-in rating tables: {v}");
    let d = h.run("defaults", json!({"group": "Rating"})).unwrap_or_else(|_| h.run("defaults", json!({})).unwrap());
    assert!(d.to_string().contains("rating.table"), "{d}");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let mut bad = Vec::new();
    let mut stack = vec![root.join("crates"), root.join("apps")];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            if p.is_dir() {
                if name != "tests" && name != "target" && !name.starts_with('.') {
                    stack.push(p);
                }
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            for (n, line) in text.lines().enumerate() {
                for k in ["capacity,", "grouping,", "resistance,", "ambient,"] {
                    if let Some(i) = line.find(k) {
                        let rest: String = line[i + k.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == ',').collect();
                        if rest.matches(',').count() >= 2 && rest.split(',').next_back().is_some_and(|x| x.parse::<f64>().is_ok()) {
                            bad.push(format!("{}:{}: {line}", p.display(), n + 1));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "rating rows outside tests/: {bad:#?}");
}

// ---------------------------------------------------------------- update maps

/// A device rating change re-checks only what it protects; an unrelated edit nothing. The counter
/// is read through `ratings {stats: true}` or `checks`' `rechecked` (named in phase 2).
#[test]
fn a_device_rating_change_rechecks_only_its_subjects() {
    let R { mut h, q01, wire_type, .. } = fixture_json(5725);
    // A second, independent protected wire under -Q02.
    let q02 = placed(&mut h, "mcb1", 200.0, 300.0);
    h.run("setprop", json!({"device": q02.hex(), "key": "rating", "value": "C4"})).unwrap();
    let l2 = placed(&mut h, "lamp", 200.0, 200.0);
    h.run("wire", json!({"points": pts(&[(200.0, 295.0), (200.0, 205.0)])})).unwrap();
    let w2 = conductor_at(&mut h, l2, "X1");
    h.run("wiretype", json!({"wire": w2.hex(), "value": wire_type})).unwrap();
    // (evaluated, retraced, re-checked subjects) of the last update.
    let last = |h: &mut H| {
        h.cfg(|p| {
            let k = p.rating();
            (k.evaluated, k.retraced, k.last.clone())
        })
    };
    let _ = last(&mut h);
    h.run("setprop", json!({"device": q01.hex(), "key": "rating", "value": "C6"})).unwrap();
    let (ev, re, set) = last(&mut h);
    assert_eq!((ev, set.len()), (1, 1), "protects[-Q01] only: {set:?}");
    assert_eq!(re, 0, "a device rating change re-checks results, never re-traces");
    h.run("setprop", json!({"device": l2.hex(), "key": "description", "value": "Lamp"})).unwrap();
    let (ev, re, _) = last(&mut h);
    assert_eq!((ev, re), (0, 0), "an unrelated edit re-checks nothing");
    h.run("wiresize", json!({"wire_type": wire_type, "size": 2.5, "amps": 34})).unwrap();
    let (ev, re, _) = last(&mut h);
    assert_eq!((ev, re), (2, 0), "a wire type change re-checks its users only, no trace");
    // A project default in area `rating`: every result, no trace.
    h.run("setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": 45})).unwrap();
    let (_, re, _) = last(&mut h);
    assert_eq!(re, 0, "a rating default re-computes results, not traces");
    // The kept results equal a fresh build after all of it.
    let (kept, built) = h.cfg(|p| {
        let d = p.ledger.document().clone();
        let k = p.rating().results.clone();
        (k, ecad_electrical::circuits::kept::Kept::build(&d).results)
    });
    assert!(kept == built, "the kept results equal a rebuild");
}

// ---------------------------------------------------------------- hostile values

#[test]
fn hostile_values_are_refused_by_the_command_and_ignored_from_a_file() {
    let R { mut h, wire, cab, .. } = fixture_json(5726);
    cable(&mut h, 250.0, "-W01", "C4", "H07RN-F 4G1.5", "12 m");
    let long = "1".repeat(10_000);
    for (k, v) in [
        ("current_drawn", json!("1e400")),
        ("current_drawn", json!(-1)),
        ("current_drawn", json!(long)),
        ("bundling", json!(0.29)),
        ("bundling", json!(1.01)),
        ("bundling", json!("21 bunched")),
        ("bundling", json!("0 bunched")),
        ("basis", json!("guess")),
        ("protected_by", json!("")),
    ] {
        let e = refused(&mut h, "rating", json!({"wire": wire.hex(), k: v}));
        assert!(!e.is_empty(), "{k} {v:.20}");
    }
    for (k, v) in [
        ("ambient", json!(-41)),
        ("ambient", json!(91)),
        ("grouped", json!(0)),
        ("grouped", json!(21)),
        ("voltage", json!(0)),
        ("voltage", json!(1001)),
        ("system", json!("ac2")),
        ("method", json!("Q")),
        ("cable_type", json!("#00000000000000000000000000000000")),
    ] {
        refused(&mut h, "rating", json!({"cable": "-W01", k: v}));
    }
    // A cable's rating inputs are typed fields, so a file cannot hold one that does not read.
    for v in ["", "1e999", "NaN", "-273", "35 °F", &"9".repeat(10_000)] {
        box_temp(&mut h, cab, v);
        let _ = h.run("ratings", json!({}));
    }
    // Wire-type fields out of range are refused when the style is written.
    for f in [json!({"rated_at": -41}), json!({"max_temperature": 251}), json!({"conductor_class": "3"}), json!({"material": "al"})] {
        assert!(h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": "Bad", "fields": f})).is_err(), "{f}");
    }
    for amps in [json!(0), json!(6301), json!("NaN")] {
        refused(&mut h, "wiresize", json!({"wire_type": "Synth power", "size": 2.5, "amps": amps}));
    }
}

// ---------------------------------------------------------------- no rating data

/// The golden project, saved with its rating data taken out, opens with no new transaction, no rating rows, no
/// rated subjects, `rating.table` none, and saves back to a file that reopens equal.
#[test]
fn a_project_with_no_rating_data_opens_unchanged_with_no_rating_rows() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ecad-file/tests/golden/project.ecadproj");
    let dir = std::env::temp_dir().join(format!("t057 alt ä {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("golden project.ecadproj");
    std::fs::copy(&src, &path).unwrap();
    let mut h = reopen(&path.display().to_string(), 5727);
    let doc = h.doc();
    let mut out = Vec::new();
    for (id, w) in doc.wires().iter().filter(|(_, w)| w.protected_by.is_some() || !w.rating.is_empty()) {
        let after = ecad_model::Wire { rating: Default::default(), protected_by: None, ..w.clone() };
        out.push(ecad_model::Op::ModifyWire { id: *id, before: w.clone(), after });
    }
    for (id, c) in doc.cables() {
        out.extend(ecad_model::Op::modify_cable(*id, c, ecad_model::Cable { rating: Default::default(), protected_by: None, ..c.clone() }));
    }
    h.cfg(|p| p.ledger.commit(ecad_model::Author::User, "no rating data", out).map(|_| ()).unwrap());
    let path = dir.join("no rating data.ecadproj");
    h.run("saveas", json!({"path": path})).unwrap();
    let mut h = reopen(&path.display().to_string(), 5728);
    let head = h.head();
    let doc = h.doc();
    assert_eq!(all_rating_rows(&mut h), 0, "no rating rows");
    let v = h.run("ratings", json!({})).unwrap();
    assert_eq!(v["total"], 0, "{v}");
    let d = h.run("defaults", json!({})).unwrap().to_string();
    assert!(d.contains("rating.table"), "the key exists");
    assert_eq!(h.head(), head, "opening and reading record nothing");
    assert!(h.doc() == doc);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A location's `rating.temperature` re-checks `at[location]` only.
#[test]
fn a_location_temperature_rechecks_only_the_wires_there() {
    let R { mut h, cab, wire_type, .. } = fixture_json(5728);
    // A second rated wire outside +CAB1 (the box ends at y 150).
    let q = placed(&mut h, "mcb1", 300.0, 120.0);
    h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "C4"})).unwrap();
    let l = placed(&mut h, "lamp", 300.0, 40.0);
    h.run("wire", json!({"points": pts(&[(300.0, 115.0), (300.0, 45.0)])})).unwrap();
    let w = conductor_at(&mut h, l, "X1");
    h.run("wiretype", json!({"wire": w.hex(), "value": wire_type})).unwrap();
    // Bring the kept results up to date first: the update is lazy, so a later read would cover the
    // wire and wire type commits too.
    h.cfg(|p| {
        p.checks();
    });
    box_temp(&mut h, cab, "44");
    let (ev, re) = h.cfg(|p| {
        let k = p.rating();
        (k.evaluated, k.retraced)
    });
    assert_eq!((ev, re), (1, 0), "only the wire in +CAB1, no trace");
}

/// A location's panel temperature can be set by a command: `rating {location}` on the location's
/// boxes, or `setprop {aids, key: panel_temperature}` on one box.
#[test]
fn a_location_temperature_can_be_set() {
    let R { mut h, cab, .. } = fixture_json(5729);
    let head = h.head();
    h.run("rating", json!({"location": "+CAB1", "temperature": 44})).unwrap();
    assert_eq!(h.head(), head + 1);
    h.run("setprop", json!({"aids": [cab.hex()], "key": "panel_temperature", "value": "45"})).unwrap();
    assert_eq!(h.head(), head + 2);
    assert_eq!(h.doc().aids()[&cab].as_box().and_then(|b| b.panel_temperature), Some(ecad_model::geometry::units::Celsius(45.0)));
}

/// The trace crosses connector pin pairs: three pairs between -Q01 and the lamp.
#[test]
fn the_trace_crosses_connector_pin_pairs() {
    let mut h = H::new(5730);
    let q = placed(&mut h, "mcb1", 10.0, 150.0);
    h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "C4"})).unwrap();
    let lamp = placed(&mut h, "lamp", 10.0, 0.0);
    for j in 0..3 {
        h.run("place", json!({"symbol": "pinpair", "at": [10.0, 40.0 + 15.0 * f64::from(j)]})).unwrap();
    }
    for j in 0..2 {
        let y = 40.0 + 15.0 * f64::from(j);
        let v = h.run("wire", json!({"points": pts(&[(10.0, y + 5.0), (10.0, y + 10.0)])})).unwrap();
        assert_eq!(v["attached"].as_array().map(Vec::len), Some(2), "{v}");
    }
    let v1 = h.run("wire", json!({"points": pts(&[(10.0, 145.0), (10.0, 75.0)])})).unwrap();
    let v2 = h.run("wire", json!({"points": pts(&[(10.0, 35.0), (10.0, 5.0)])})).unwrap();
    for v in [v1, v2] {
        assert_eq!(v["attached"].as_array().map(Vec::len), Some(2), "{v}");
    }
    let w = conductor_at(&mut h, lamp, "X1");
    h.run("rating", json!({"wire": w.hex(), "basis": "manual", "manual": 10})).unwrap();
    let r = wire_r(&mut h, w);
    assert_eq!(device_in(&r), Some(4.0), "{r}");
}

// ---------------------------------------------------------------- spare cores (cable view)

/// Three wires between lamp pairs (both ends attached), slashed as `tag` with type `type_text`.
fn cored(h: &mut H, x0: f64, tag: &str, type_text: &str) -> ecad_model::CableId {
    for i in 0..3 {
        let x = x0 + 20.0 * f64::from(i);
        placed(h, "lamp", x, 200.0);
        placed(h, "lamp", x, 40.0);
        let v = h.run("wire", json!({"points": pts(&[(x, 195.0), (x, 45.0)])})).unwrap();
        assert_eq!(v["attached"].as_array().map(Vec::len), Some(2), "fixture: both ends attached: {v}");
    }
    let v = h.run("cableslash", json!({"from": [x0 - 5.0, 120.0], "to": [x0 + 45.0, 120.0], "tag": tag})).unwrap();
    let k = ecad_model::CableId::parse(&s(&v["cable"])).unwrap();
    h.run("setprop", json!({"cable": k.hex(), "key": "cores", "value": type_text})).unwrap();
    k
}

fn open_of(h: &mut H, k: ecad_model::CableId) -> Vec<ecad_electrical::styles::cable::OpenCore> {
    let d = h.doc();
    ecad_electrical::styles::cable::open_cores(&d, k)
}

/// An unwired, unticked core is a `core-open` Warning (a spare core does not stop a release); `unused.<core>` clears it in one
/// transaction; undo brings it back; redo clears it again.
#[test]
fn core01_an_unticked_spare_core_is_a_warning_until_ticked_not_used() {
    let mut h = H::new(5731);
    let k = cored(&mut h, 100.0, "-W01", "H07RN-F 4G1.5");
    let open = open_of(&mut h, k);
    assert_eq!(open.len(), 1, "4 offered, 3 used: {open:?}");
    let label = open[0].label.clone();
    let rows = checks_of(&mut h, "core-open");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let t = rows[0].to_string();
    assert!(t.contains("\"severity\":\"warning\""), "a Warning: {t}");
    assert!(t.contains(&format!("\"which\":\"-W01 {label}\"")) && t.contains("Cable core not assigned"), "{t}");
    let head = h.head();
    h.run("setprop", json!({"cable": k.hex(), "key": format!("unused.{label}"), "value": "yes"})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert!(checks_of(&mut h, "core-open").is_empty(), "ticked: no warning");
    h.cmdline("u");
    assert_eq!(checks_of(&mut h, "core-open").len(), 1, "undo brings it back");
    h.cmdline("redo");
    assert!(checks_of(&mut h, "core-open").is_empty(), "redo clears it again");
    // Unticking (null) brings it back too.
    h.run("setprop", json!({"cable": k.hex(), "key": format!("unused.{label}"), "value": null})).unwrap();
    assert_eq!(checks_of(&mut h, "core-open").len(), 1);
}

/// A project saved with an automatic spare (no `unused.` key) opens without a crash and shows a
/// clear `core-open` Warning; the golden project converts and its checks run.
#[test]
fn core03_an_old_projects_spare_core_is_a_clear_warning() {
    let mut h = H::new(5733);
    let k = cored(&mut h, 100.0, "-W01", "4G1.5");
    let dir = std::env::temp_dir().join(format!("t057 cores ä {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old spare.ecadproj").display().to_string();
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    h.s.execute("saveas", &json!({"path": path})).unwrap();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    drop(h);
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &path, 5733).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let head = h.head();
    let rows = checks_of(&mut h, "core-open");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let t = rows[0].to_string();
    assert!(t.contains("\"severity\":\"warning\"") && t.contains("\"which\":\"-W01 ") && t.contains("Cable core not assigned"), "{t}");
    assert!(t.contains("\"page\":\"1\""), "goes to the cable's page: {t}");
    assert_eq!(h.head(), head, "opening and checking record nothing");
    assert!(!open_of(&mut h, k).is_empty());
    // The golden project: opened, checked; any core row reads clearly.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ecad-file/tests/golden/project.ecadproj");
    let old = dir.join("golden.ecadproj");
    std::fs::copy(&src, &old).unwrap();
    let v2 = old.display().to_string();
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &v2, 5734).unwrap();
    let mut g = H { s, project, trail: Vec::new() };
    for r in checks_of(&mut g, "core-open") {
        assert!(r.to_string().contains("mark it spare"), "{r}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `unused.<core>` with a core the cable does not have, malformed or oversized labels, and
/// junk values is refused in bounded words; nothing written; the core stays an error.
#[test]
fn core04_hostile_unused_keys_and_values_are_refused() {
    let mut h = H::new(5735);
    let k = cored(&mut h, 100.0, "-W01", "H07RN-F 4G1.5");
    let label = open_of(&mut h, k)[0].label.clone();
    let cases: Vec<(String, Value)> = vec![
        ("unused.99".into(), json!("yes")),
        ("unused.-1".into(), json!("yes")),
        ("unused.0".into(), json!("yes")),
        ("unused.".into(), json!("yes")),
        ("unused.4294967296".into(), json!("yes")),
        (format!("unused.{}", "9".repeat(10_000)), json!("yes")),
        ("unused.1\u{7}".into(), json!("yes")),
        (format!("unused.{label}"), json!("maybe")),
        (format!("unused.{label}"), json!("x".repeat(10_000))),
        (format!("unused.{label}"), json!(42)),
        (format!("unused.{label}"), json!("yes\u{0}")),
    ];
    let mut accepted = Vec::new();
    for (key, value) in &cases {
        let head = h.head();
        match h.run("setprop", json!({"cable": k.hex(), "key": key, "value": value})) {
            Ok(_) => {
                accepted.push(format!("{:.40} = {:.20}", key, value.to_string()));
                h.cmdline("u");
            }
            Err(e) => {
                assert!(e.chars().count() <= 400, "a bounded refusal: {} chars", e.chars().count());
                assert_eq!(h.head(), head, "{key:.40}: nothing written");
            }
        }
    }
    assert_eq!(checks_of(&mut h, "core-open").len(), 1, "the real core is still an error");
    assert!(accepted.is_empty(), "accepted instead of refused: {accepted:#?}");
}
