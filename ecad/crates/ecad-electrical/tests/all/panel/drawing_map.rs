//! The drawing map reader: a good map reads and writes back the same; every hostile file is refused in its own
//! words, none panics.

use ecad_electrical::panel::drawing_map::{self, MAX_BYTES};
use serde_json::{Value, json};

fn good() -> Value {
    json!({
        "format": "ecad.panel-drawing",
        "version": 1,
        "made_by": "A 3D program 1.0",
        "built_from": "9f2c".repeat(16),
        "enclosure": format!("enc-{:032x}", 0x20),
        "sheet": { "name": "Panel +CP1", "size": [420, 297], "drawing_area": [[10, 10], [410, 240]] },
        "views": [
            { "name": "Front", "looks_at": "plate", "scale": 0.2,
              "devices": [ { "id": format!("cmp-{:032x}", 0x51), "tag": "-K01", "outline": [[112, 140], [123, 140], [123, 162], [112, 162]] } ] },
            { "name": "Door", "looks_at": "door", "devices": [] },
            { "name": "Section A-A", "looks_at": "other", "devices": [] }
        ],
        "devices": [
            { "id": format!("cmp-{:032x}", 0x51),
              "exported": { "placement": { "face": "plate", "at": [62.5, 600], "rail": format!("pni-{:032x}", 0x40) }, "size": [45, 90, 75],
                            "manufacturer": "ACME", "manufacturer_part_no": null },
              "in_3d": { "placement": { "face": "door", "at": [102.5, 600] } } }
        ]
    })
}

fn read(v: &Value) -> Result<ecad_model::DrawingMap, String> {
    drawing_map::read(v.to_string().as_bytes()).map_err(|e| e.to_string())
}

#[test]
fn a_good_map_reads_and_writes_back_the_same() {
    let map = read(&good()).unwrap();
    assert_eq!(map.views.len(), 3);
    assert_eq!(map.views.iter().map(|v| v.scale).collect::<Vec<_>>(), [Some(0.2), None, None], "a view without a scale reads as none");
    assert_eq!(map.enclosure, ecad_model::EnclosureId(0x20));
    assert_eq!(map.first_view_of(ecad_model::DeviceId(0x51)).map(|(i, _)| i), Some(0));
    let (was, now) = (&map.devices[0].exported, map.devices[0].in_3d.as_ref().unwrap());
    assert_eq!(was.place.as_ref().unwrap().rail, Some(ecad_model::PanelItemId(0x40)));
    assert!(was.manufacturer_part_no.is_none() && now.size.is_none(), "a null and a missing value are both not known");
    let text = drawing_map::text(&map).unwrap();
    assert_eq!(drawing_map::read(text.as_bytes()).unwrap(), map);
}

#[test]
fn hostile_maps_are_refused_in_words() {
    let with = |f: &dyn Fn(&mut Value)| {
        let mut v = good();
        f(&mut v);
        v
    };
    let outline = |n: usize| Value::Array((0..n).map(|i| json!([i as f64, (i % 7) as f64])).collect());
    let cases: Vec<(&str, Value, &str)> = vec![
        ("wrong format", with(&|v| v["format"] = json!("ecad.panel-exchange")), "format is not"),
        ("version 2", with(&|v| v["version"] = json!(2)), "only version 1"),
        ("unknown field", with(&|v| v["sheet"]["colour"] = json!("red")), "unknown field"),
        ("65 views", with(&|v| v["views"] = Value::Array(vec![v["views"][1].clone(); 65])), "more than 64 views"),
        ("65-point outline", with(&|v| v["views"][0]["devices"][0]["outline"] = outline(65)), "outline of 65 points"),
        ("2-point outline", with(&|v| v["views"][0]["devices"][0]["outline"] = outline(2)), "outline of 2 points"),
        ("a point at 20,000 mm", with(&|v| v["views"][0]["devices"][0]["outline"][0] = json!([20000, 0])), "view 1 has a point outside the sheet"),
        ("a sheet of 0", with(&|v| v["sheet"]["size"] = json!([0, 297])), "sheet size"),
        (
            "duplicate ids",
            with(&|v| {
                let d = v["views"][0]["devices"][0].clone();
                v["views"][0]["devices"] = json!([d.clone(), d]);
            }),
            "names device",
        ),
        ("a 300-character tag", with(&|v| v["views"][0]["devices"][0]["tag"] = json!("K".repeat(300))), "can read"),
        ("not a device id", with(&|v| v["views"][0]["devices"][0]["id"] = json!("dev-1")), "not a device id"),
        ("not an enclosure id", with(&|v| v["enclosure"] = json!("enc-zz")), "not an enclosure id"),
        ("not a fingerprint", with(&|v| v["built_from"] = json!("9f2c")), "not a fingerprint"),
        ("a word not known", with(&|v| v["views"][0]["looks_at"] = json!("roof")), "allowed: plate, door, other"),
        ("a string for a number", with(&|v| v["sheet"]["size"] = json!(["420", 297])), "can read"),
        (
            "an area past the sheet",
            with(&|v| v["sheet"]["drawing_area"] = json!([[10, 10], [430, 240]])),
            "drawing area has a point outside the sheet",
        ),
        ("an area below 0", with(&|v| v["sheet"]["drawing_area"] = json!([[-1, 10], [410, 240]])), "drawing area has a point outside the sheet"),
        ("an area's corners swapped", with(&|v| v["sheet"]["drawing_area"] = json!([[410, 240], [10, 10]])), "not below and left"),
        ("an empty area", with(&|v| v["sheet"]["drawing_area"] = json!([[10, 10], [10, 240]])), "not below and left"),
        ("an outline past the sheet", with(&|v| v["views"][0]["devices"][0]["outline"][0] = json!([421, 0])), "view 1 has a point outside the sheet"),
        ("a scale of 0", with(&|v| v["views"][0]["scale"] = json!(0)), "view 1's scale is not a number more than 0 and at most 1"),
        ("a scale over 1", with(&|v| v["views"][1]["scale"] = json!(5)), "view 2's scale is not a number more than 0 and at most 1"),
        ("a negative scale", with(&|v| v["views"][0]["scale"] = json!(-0.2)), "view 1's scale"),
        ("a string for a scale", with(&|v| v["views"][0]["scale"] = json!("1:5")), "can read"),
        (
            "a device twice in devices",
            with(&|v| {
                let d = v["devices"][0].clone();
                v["devices"] = json!([d.clone(), d]);
            }),
            "devices name",
        ),
        ("devices naming no device id", with(&|v| v["devices"][0]["id"] = json!("dev-1")), "not a device id"),
        ("a rail that is not an id", with(&|v| v["devices"][0]["exported"]["placement"]["rail"] = json!("rail 1")), "not a rail id"),
        ("a place off any panel", with(&|v| v["devices"][0]["in_3d"]["placement"]["at"] = json!([1e9, 0])), "a place or size that is not"),
        ("a size below 0", with(&|v| v["devices"][0]["exported"]["size"] = json!([-1, 90, 75])), "a place or size that is not"),
        ("an outline below 0", with(&|v| v["views"][0]["devices"][0]["outline"][0] = json!([5, -0.5])), "view 1 has a point outside the sheet"),
    ];
    for (what, v, want) in cases {
        let e = read(&v).expect_err(what);
        assert!(e.starts_with("The drawing map is not one ECAD can read: ") && e.contains(want), "{what}: {e}");
    }
    // Not JSON at all, a NaN, a number out of range; then a file over the cap.
    let nan = good().to_string().replacen("420", "NaN", 1);
    let huge = good().to_string().replacen("420", "1e400", 1);
    for (what, bytes) in [("garbage", b"\xff\xfe{".to_vec()), ("NaN", nan.into_bytes()), ("1e400", huge.into_bytes())] {
        let e = drawing_map::read(&bytes).expect_err(what).to_string();
        assert!(e.starts_with("The drawing map is not one ECAD can read: "), "{what}: {e}");
    }
    assert!(drawing_map::read(format!("{}{}", " ".repeat(MAX_BYTES), good()).as_bytes()).unwrap_err().to_string().contains("larger than 4 MiB"));
}

/// The reference doc's example map reads.
#[test]
fn the_reference_example_reads() {
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/reference/panel-exchange.md")).unwrap();
    let section = doc.split("## The drawing map").nth(1).expect("the drawing map section");
    let example = section.split("```json").nth(1).and_then(|s| s.split("```").next()).expect("its example");
    let map = drawing_map::read(example.as_bytes()).unwrap();
    assert_eq!(map.views.len(), 2);
    assert_eq!(map.views[0].scale, Some(0.2));
    assert_eq!(map.made_by.as_ref().map(|t| t.as_str()), Some("A 3D program 1.0"));
}
