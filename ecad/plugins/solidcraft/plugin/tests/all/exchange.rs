//! Reading the panel exchange file: the reference's example reads, and every kind of file the reference says a
//! reader refuses is refused in words.

use ecad_solidcraft_plugin::Error;
use ecad_solidcraft_plugin::exchange::{Face, read};
use serde_json::{Value, json};

use crate::common::{example_text, example_value, sealed};

fn refused(v: &Value) -> String {
    match read(v.to_string().as_bytes()) {
        Err(Error::Invalid { reason, .. }) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn the_reference_example_reads_with_its_fingerprint() {
    let x = read(example_text().as_bytes()).unwrap();
    assert_eq!(x.location_name(), "+CP1");
    assert_eq!(x.devices.len(), 3);
    assert!(x.devices.iter().any(|d| d.placement.as_ref().is_some_and(|p| p.face == Face::Door)));
}

#[test]
fn a_file_changed_after_export_is_refused() {
    let mut v = example_value();
    v["devices"][1]["tag"] = json!("-K99");
    assert!(refused(&v).contains("fingerprint"));
}

#[test]
fn another_format_or_version_is_refused_before_its_shape() {
    let mut v = example_value();
    v["version"] = json!(2);
    v["surprise"] = json!(1);
    assert!(refused(&v).contains("version"));
    let mut v = example_value();
    v["format"] = json!("ecad.panel-drawing");
    assert!(refused(&v).contains("format"));
}

#[test]
fn an_unknown_key_a_bad_length_or_a_bad_turn_is_refused() {
    let mut v = example_value();
    v["devices"][1]["colour"] = json!("red");
    assert!(read(sealed(v).as_bytes()).is_err());
    let mut v = example_value();
    v["runs"][0]["colour"] = json!("red");
    assert!(read(sealed(v).as_bytes()).is_err());
    let mut v = example_value();
    v["devices"][1]["size"] = json!([45.0, 1.0e9, 75.0]);
    assert!(read(sealed(v).as_bytes()).is_err());
    let mut v = example_value();
    v["devices"][1]["placement"]["turn"] = json!(45);
    assert!(read(sealed(v).as_bytes()).is_err());
}
