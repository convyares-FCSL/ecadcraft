//! The drawing map reader: a good map reads and writes back the same; every hostile file is refused in its own
//! words, none panics.

use ecad_electrical::panel::drawing_map::{self, MAX_BYTES, MapFile};
use serde_json::{Value, json};

/// `+CP1+DOOR`, under the cabinet's location.
fn door() -> Value {
    json!({ "id": format!("loc-{:032x}", 0x11), "designation": "+CP1+DOOR" })
}

fn good() -> Value {
    json!({
        "format": "ecad.panel-drawing",
        "version": 3,
        "made_by": "A 3D program 1.0",
        "built_from": "9f2c".repeat(16),
        "dxf": { "bytes": 4096, "sha256": "5a".repeat(32) },
        "enclosure": format!("enc-{:032x}", 0x20),
        "sheet": { "name": "Panel +CP1", "size": [420, 297], "drawing_area": [[10, 10], [410, 240]] },
        "views": [
            { "name": "Front", "looks_at": "plate", "scale": 0.2,
              "devices": [ { "id": format!("cmp-{:032x}", 0x51), "enclosure": format!("enc-{:032x}", 0x20), "location": door(), "tag": "-K01", "outline": [[112, 140], [123, 140], [123, 162], [112, 162]] } ] },
            { "name": "Door", "looks_at": "door", "devices": [] },
            { "name": "Section A-A", "looks_at": "other", "devices": [] }
        ],
        "devices": [
            { "id": format!("cmp-{:032x}", 0x51), "enclosure": format!("enc-{:032x}", 0x20), "location": door(),
              "exported": { "placement": { "face": "plate", "at": [62.5, 600], "rail": format!("pni-{:032x}", 0x40) }, "size": [45, 90, 75],
                            "manufacturer": "ACME", "manufacturer_part_no": null },
              "in_3d": { "placement": { "face": "door", "at": [102.5, 600] } } }
        ]
    })
}

fn read(v: &Value) -> Result<MapFile, String> {
    drawing_map::read(v.to_string().as_bytes()).map_err(|e| e.to_string())
}

#[test]
fn a_good_map_reads_and_writes_back_the_same() {
    let file = read(&good()).unwrap();
    let map = &file.map;
    assert_eq!(file.locations[&ecad_model::DeviceId(0x51)].designation, "+CP1+DOOR");
    assert_eq!(map.views.len(), 3);
    assert_eq!(map.views.iter().map(|v| v.scale).collect::<Vec<_>>(), [Some(0.2), None, None], "a view without a scale reads as none");
    assert_eq!(map.enclosure, ecad_model::EnclosureId(0x20));
    assert_eq!(map.first_view_of(ecad_model::DeviceId(0x51)).map(|(i, _)| i), Some(0));
    let (was, now) = (&map.devices[0].exported, map.devices[0].in_3d.as_ref().unwrap());
    assert_eq!(was.place.as_ref().unwrap().rail, Some(ecad_model::PanelItemId(0x40)));
    assert!(was.manufacturer_part_no.is_none() && now.size.is_none(), "a null and a missing value are both not known");
    let text = drawing_map::text(&file).unwrap();
    assert_eq!(drawing_map::read(text.as_bytes()).unwrap(), file);
}

/// The DXF a map names is told from another by its hash, and by its length alone when the map gives no hash.
#[test]
fn a_map_knows_its_dxf() {
    use ecad_model::objects::underlay::AssetHash;
    let (its, other) = (AssetHash([0x5a; 32]), AssetHash([0x5b; 32]));
    let mark = read(&good()).unwrap().dxf;
    assert_eq!([mark.is_of(4096, &its), mark.is_of(4096, &other), mark.is_of(4095, &its)], [true, false, false]);
    let mut by_length = good();
    by_length["dxf"].as_object_mut().unwrap().remove("sha256");
    let mark = read(&by_length).unwrap().dxf;
    assert_eq!([mark.is_of(4096, &other), mark.is_of(4095, &other)], [true, false]);
}

/// Every face of an enclosure is a word both a view and a place can say. ECAD keeps the plate and the door; the other four
/// are a view of something else and a place it does not know.
#[test]
fn a_view_and_a_place_on_any_face_read() {
    use ecad_model::objects::{panel::Face, underlay::LooksAt};
    let cases = [
        ("plate", LooksAt::Plate, Some(Face::Plate)),
        ("door", LooksAt::Door, Some(Face::Door)),
        ("left", LooksAt::Other, None),
        ("right", LooksAt::Other, None),
        ("top", LooksAt::Other, None),
        ("bottom", LooksAt::Other, None),
    ];
    for (word, looks_at, face) in cases {
        let mut v = good();
        v["views"][0]["looks_at"] = json!(word);
        v["devices"][0]["in_3d"]["placement"]["face"] = json!(word);
        let map = read(&v).unwrap().map;
        let place = map.devices[0].in_3d.as_ref().unwrap().place.as_ref().map(|p| p.face);
        assert_eq!((map.views[0].looks_at, place), (looks_at, face), "{word}");
    }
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
        ("version 4", with(&|v| v["version"] = json!(4)), "only version 3"),
        ("an older version", with(&|v| v["version"] = json!(2)), "it is version 2 and only version 3 is read: update the 3D program's ECAD plugin"),
        ("no DXF named", with(&|v| drop(v.as_object_mut().unwrap().remove("dxf"))), "missing field `dxf`"),
        ("a DXF's hash that is not one", with(&|v| v["dxf"]["sha256"] = json!("5a")), "its dxf's sha256 is not 64 hex digits"),
        ("a DXF of less than nothing", with(&|v| v["dxf"]["bytes"] = json!(-1)), "can read"),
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
        ("a word not known", with(&|v| v["views"][0]["looks_at"] = json!("roof")), "unknown variant `roof`"),
        ("a face not in the list", with(&|v| v["devices"][0]["in_3d"]["placement"]["face"] = json!("back")), "unknown variant `back`"),
        (
            "a view entry of another cabinet",
            with(&|v| v["views"][0]["devices"][0]["enclosure"] = json!(format!("enc-{:032x}", 0x21))),
            "is in enclosure",
        ),
        ("a device of another cabinet", with(&|v| v["devices"][0]["enclosure"] = json!(format!("enc-{:032x}", 0x21))), "is in enclosure"),
        ("a location with no id", with(&|v| v["devices"][0]["location"]["id"] = json!("+CP1")), "not an id and a designation"),
        ("one device in two locations", with(&|v| v["devices"][0]["location"]["designation"] = json!("+CP1")), "two locations"),
        ("no location", with(&|v| drop(v["devices"][0].as_object_mut().unwrap().remove("location"))), "missing field `location`"),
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
    let map = drawing_map::read(example.as_bytes()).unwrap().map;
    assert_eq!(map.views.len(), 2);
    assert_eq!(map.views[0].scale, Some(0.2));
    assert_eq!(map.made_by.as_ref().map(|t| t.as_str()), Some("A 3D program 1.0"));
}
