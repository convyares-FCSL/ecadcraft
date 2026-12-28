//! Reading the panel exchange file: the reference's example reads, and every kind of file the reference says a
//! reader refuses is refused in words.

use ecad_solidcraft_plugin::Error;
use ecad_solidcraft_plugin::exchange::{Face, read};
use serde_json::{Value, json};

use crate::common::{example_text, example_value, fitted_plate, sealed, through_device};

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
    assert!(x.devices.iter().any(|d| d.placement.as_ref().is_some_and(|p| p.face == Face::DoorOutside)));
}

#[test]
fn a_file_changed_after_export_is_refused() {
    let mut v = example_value();
    v["devices"][1]["tag"] = json!("-K99");
    assert!(refused(&v).contains("fingerprint"));
}

/// ECAD names the drawing it last took of this enclosure; taking one does not change the panel's fingerprint.
#[test]
fn the_drawing_ecad_last_took_is_read_outside_the_fingerprint() {
    let mut v = example_value();
    assert_eq!(read(v.to_string().as_bytes()).unwrap().drawing_taken, None);
    v["drawing_taken"] = json!("ab".repeat(32));
    assert_eq!(read(v.to_string().as_bytes()).unwrap().drawing_taken, Some("ab".repeat(32)));
    v["drawing_taken"] = json!("AB".repeat(32));
    assert!(refused(&v).contains("drawing_taken"));
    v.as_object_mut().unwrap().remove("drawing_taken");
    assert!(refused(&v).contains("drawing_taken"), "every key is written");
}

#[test]
fn another_format_or_version_is_refused_before_its_shape() {
    let mut v = example_value();
    v["version"] = json!(6);
    v["surprise"] = json!(1);
    assert!(refused(&v).contains("update the plugin"));
    v["version"] = json!(4);
    assert!(refused(&v).contains("version 4") && refused(&v).contains("export the panel again"), "{}", refused(&v));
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

#[test]
fn a_bad_id_a_missing_rail_or_a_negative_size_is_refused_in_words() {
    let mut v = example_value();
    v["devices"][1]["id"] = json!("cmp-51");
    assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains("cmp-51")));
    let mut v = example_value();
    v["project"]["id"] = json!("prj-1");
    assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains("prj-1")));
    let mut v = example_value();
    v["enclosure"]["id"] = json!("box-00000000000000000000000000000020");
    assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains("enc-")));
    let mut v = example_value();
    v["devices"][1]["placement"]["rail"] = json!("pni-000000000000000000000000000000ff");
    assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains("not a rail")));
    let mut v = example_value();
    v["devices"][1]["placement"]["rail"] = json!("pni-00000000000000000000000000000041");
    assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains("not a rail")), "the trunking run is no rail");
    let mut v = example_value();
    v["devices"][1]["size"] = json!([-45.0, 90.0, 75.0]);
    assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains("below zero")));
    let mut v = example_value();
    v["devices"][1]["placement"]["at"] = json!([-10.0, 600.0]);
    assert!(read(sealed(v).as_bytes()).is_ok(), "a place left of the plate is allowed");
}

/// The plugin hashes what ECAD hashes. The reference example is ECAD's own export (ECAD's
/// `the_reference_doc_example_reads` pins it to ECAD's writer), so it reads; the fields ECAD leaves out of the
/// fingerprint can change without it, and any other change is refused.
#[test]
fn the_fingerprint_covers_what_ecads_covers() {
    assert!(read(example_text().as_bytes()).is_ok(), "ECAD's export reads with ECAD's fingerprint");
    let mut v = example_value();
    v["project"]["name"] = json!("Line 3");
    v["enclosure"]["description"] = json!("Main cabinet");
    v["devices"][1]["description"] = json!("Pump contactor");
    assert!(read(v.to_string().as_bytes()).is_ok(), "names and descriptions are not in the fingerprint");
    for (path, value) in [("tag", json!("-K99")), ("size", json!([45.0, 90.0, 80.0]))] {
        let mut v = example_value();
        v["devices"][1][path] = value;
        assert!(refused(&v).contains("fingerprint"), "a device's {path} is in the fingerprint");
    }
    let mut v = example_value();
    v["enclosure"]["location"]["designation"] = json!("+CP2");
    assert!(refused(&v).contains("fingerprint"), "the enclosure's location is in the fingerprint");
    let mut v = example_value();
    v["devices"][1]["location"]["designation"] = json!("+CP1+DOOR");
    assert!(refused(&v).contains("fingerprint"), "a device's location is in the fingerprint");
}

/// A file ECAD's `panelexport` wrote (the cabinet with devices, rails, trunking, cut-outs and fitted plates on its walls that the end-to-end test
/// `trip::a_cabinet_with_things_on_its_walls_goes_there_and_back_twice` builds) reads with its fingerprint: if ECAD and the plugin hash different
/// fields, this fails. Remake it from a new export when the format changes.
#[test]
fn a_real_ecad_export_reads_with_its_fingerprint() {
    let x = read(include_bytes!("../fixtures/ecad-export.panel.json")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(x.location_name(), "+CP1");
    assert_eq!((x.devices.len(), x.runs.len(), x.cut_outs.len(), x.fitted_plates.len()), (6, 3, 3, 2));
    let through: Vec<Option<f64>> = x.devices.iter().map(|d| d.behind).collect();
    assert_eq!(through, [Some(35.0), None, Some(20.0), None, Some(10.0), None]);
}

/// One file is one enclosure, whatever its location is called; an entry of another is refused, and so is a location that is
/// not an id and a designation.
#[test]
fn an_entry_of_another_enclosure_and_a_broken_location_are_refused_in_words() {
    for (list, name) in [("devices", "-K01"), ("runs", "pni-00000000000000000000000000000040")] {
        let mut v = example_value();
        v[list][1]["enclosure"] = json!("enc-000000000000000000000000000000ff");
        assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains(&format!("{name} is in enclosure enc-"))), "{list}");
    }
    for (key, value) in [("id", "+CP1"), ("designation", " ")] {
        let mut v = example_value();
        v["devices"][1]["location"][key] = json!(value);
        assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains("the location")), "{key}");
    }
    let mut v = example_value();
    v["enclosure"]["location"]["designation"] = json!("+CP1+A");
    assert_eq!(read(sealed(v).as_bytes()).unwrap().location_name(), "+CP1+A", "a cabinet under another location");
}

/// A face is one of ECAD's twelve words.
#[test]
fn each_of_the_twelve_faces_is_read_and_no_other_word() {
    let on = |word: &str| {
        let mut v = example_value();
        v["devices"][2]["placement"]["face"] = json!(word);
        read(sealed(v).as_bytes())
    };
    for face in Face::ALL {
        assert_eq!(on(face.word()).unwrap().devices[2].placement.as_ref().unwrap().face, face);
    }
    for word in ["door", "left", "back-inside", "roof"] {
        assert!(on(word).is_err(), "{word}");
    }
}

#[test]
fn a_fitted_plate_is_read_with_what_is_on_it_and_a_plate_that_is_not_there_is_refused() {
    let plate = fitted_plate(0x60, "gland", "bottom-outside", [300.0, 120.0], [200.0, 100.0]);
    let id = plate["id"].clone();
    let mut v = example_value();
    v["enclosure"]["room"] = json!(210.5);
    v["fitted_plates"] = json!([plate]);
    let mut on_it = through_device(9, "bottom-outside", [300.0, 120.0], [20.0, 20.0, 40.0], 12.0);
    on_it["placement"]["plate"] = id.clone();
    v["devices"].as_array_mut().unwrap().push(on_it);
    let x = read(sealed(v.clone()).as_bytes()).unwrap_or_else(|e| panic!("{e}"));
    let d = x.devices.last().unwrap();
    assert_eq!((x.enclosure.room, d.behind, d.goes_through()), (Some(210.5), Some(12.0), true));
    assert_eq!((x.fitted_plates[0].usage.word(), d.placement.as_ref().unwrap().plate.as_deref()), ("gland", id.as_str()));
    // A run, a cut-out and a device each name a plate of the file.
    let lost = json!("pni-000000000000000000000000000000ff");
    let mut run = v.clone();
    run["runs"][0]["plate"] = lost.clone();
    let mut device = v.clone();
    device["devices"][3]["placement"]["plate"] = lost.clone();
    let mut cut = v.clone();
    cut["cut_outs"] = json!([{"id": "pni-00000000000000000000000000000070", "enclosure": v["enclosure"]["id"], "face": "bottom-outside", "plate": lost,
        "at": [300.0, 120.0], "shape": {"round": 20.0}, "note": null}]);
    for v in [run, device, cut] {
        assert!(read(sealed(v).as_bytes()).is_err_and(|e| e.to_string().contains("fitted plate pni-000000000000000000000000000000ff")));
    }
    let mut elsewhere = v.clone();
    elsewhere["fitted_plates"][0]["enclosure"] = json!("enc-000000000000000000000000000000ff");
    assert!(read(sealed(elsewhere).as_bytes()).is_err_and(|e| e.to_string().contains("is in enclosure enc-")));
    v["fitted_plates"][0].as_object_mut().unwrap().remove("size");
    assert!(read(sealed(v).as_bytes()).is_err());
}
