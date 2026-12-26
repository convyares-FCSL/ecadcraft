//! The drawing map stays within the reference's limits whatever the views hold.

use ecad_solidcraft_plugin::drawing_map::{DxfMark, Home, LooksAt, Map, MapDevice, MapView};
use ecad_solidcraft_plugin::exchange::Location;

fn map(devices: Vec<MapDevice>) -> Map {
    Map {
        made_by: "test".into(),
        built_from: "0".repeat(64),
        dxf: Some(DxfMark::of(b"abc")),
        enclosure: format!("enc-{}", "0".repeat(32)),
        sheet_name: "Panel +CP1".into(),
        sheet_size: [420.0, 297.0],
        drawing_area: None,
        views: vec![MapView { name: "Plate".into(), looks_at: LooksAt::Plate, scale: 0.0002, devices }],
        devices: Vec::new(),
    }
}

fn dev(id: &str, tag: &str, outline: Vec<[f64; 2]>) -> MapDevice {
    let location = Location { id: format!("loc-{}", "0".repeat(32)), designation: "+CP1".into() };
    MapDevice { id: id.into(), home: Home { enclosure: format!("enc-{}", "0".repeat(32)), location }, tag: Some(tag.into()), outline }
}

#[test]
fn a_device_appears_once_per_view_with_at_least_three_points() {
    let sq = vec![[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]];
    let m = map(vec![dev("cmp-a", "-K1", sq.clone()), dev("cmp-a", "-K1", sq), dev("cmp-b", "-K2", vec![[1.0, 1.0], [2.0, 2.0]])]);
    let v = m.to_json();
    assert_eq!(v["views"][0]["devices"].as_array().unwrap().len(), 1);
}

#[test]
fn the_map_names_its_dxf_by_length_and_by_hash_when_it_is_known() {
    let mut m = map(vec![]);
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(m.to_json()["dxf"], serde_json::json!({"bytes": 3, "sha256": hash}));
    m.dxf = Some(DxfMark::of_length(5_000_000));
    assert_eq!(m.to_json()["dxf"], serde_json::json!({"bytes": 5_000_000}));
}

#[test]
fn a_view_gives_its_scale_unrounded() {
    let v = map(vec![]).to_json();
    assert_eq!(v["views"][0]["scale"].as_f64(), Some(0.0002), "1:5000 is not rounded away");
}

#[test]
fn numbers_are_rounded_and_long_texts_cut() {
    let m = map(vec![dev("cmp-a", &"x".repeat(400), vec![[1.23456789, 1.0], [2.0, 1.0], [2.0, 2.0]])]);
    let v = m.to_json();
    let d = &v["views"][0]["devices"][0];
    assert!(d["tag"].as_str().unwrap().chars().count() <= 256);
    assert!((d["outline"][0][0].as_f64().unwrap() - 1.23456789).abs() <= 0.0005, "rounded to the nearest 0.001");
    let file = String::from_utf8(m.to_file().unwrap()).unwrap();
    assert!(file.ends_with('\n'));
    assert_eq!(serde_json::from_str::<serde_json::Value>(&file).unwrap(), v);
}
