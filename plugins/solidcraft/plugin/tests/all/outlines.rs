//! The outline of each device from the cabinet's left in what `export` writes: of all of it as it stands, made once for its like and kept.

use serde_json::{Value, json};

use crate::common::{door_device, plate_device, sealed, with_devices};
use crate::export::{Cabinet, device, locate, on_walls};

const SIZE: Option<[f64; 3]> = Some([40.0, 80.0, 60.0]);

/// A block 10 deep and `high` high on the front of the box of `tag`, at its foot.
fn with_nose(c: &mut Cabinet, tag: &str, high: f64) {
    let (lo, hi) = c.stand.corners(tag);
    let at = c.stand.at(tag);
    let name = format!("{tag} nose");
    c.stand.components[at].bodies.push(name.clone());
    c.stand.bodies.insert(name, ([lo[0], lo[1] - 10.0, lo[2]], [hi[0], lo[1], lo[2] + high]));
}

fn from_left(file: &Value, tag: &str) -> Value {
    file["devices"].as_array().unwrap().iter().find(|d| d["tag"] == tag).unwrap()["from_left"]
        .as_str()
        .map_or(Value::Null, |v| file["views"][v].clone())
}

fn outline(size: [i64; 2], path: Value) -> Value {
    json!({"size": size, "lines": [], "outline": [{"holes": [], "outer": {"path": path}}]})
}

fn block(w: i64, h: i64) -> Value {
    outline([w, h], json!([[0, 0], [w, 0], [w, h], [0, h]]))
}

/// 70 deep with its nose towards the door.
fn nosed(h: i64) -> Value {
    outline([7000, h], json!([[0, 0], [7000, 0], [7000, 2000], [6000, 2000], [6000, h], [0, h]]))
}

/// -K1 and -K2 alike with a nose at the foot, -K3 lying on its side with one, and -K4 a plain box.
fn cabinet() -> Cabinet {
    let mut c = Cabinet::of(with_devices(vec![
        plate_device(1, [100.0, 600.0], SIZE, 0, true),
        plate_device(2, [300.0, 300.0], SIZE, 0, false),
        plate_device(3, [400.0, 300.0], SIZE, 90, false),
        plate_device(4, [100.0, 300.0], SIZE, 90, false),
    ]));
    ["-K1", "-K2", "-K3"].iter().for_each(|tag| with_nose(&mut c, tag, 20.0));
    c
}

#[test]
fn a_device_on_the_plate_has_its_outline_as_it_stands() {
    let mut c = cabinet();
    let sent = c.export();
    assert_eq!((&sent["views_drawn_now"], &sent["outlines_drawn_now"]), (&json!(2), &json!(2)), "-K1 and -K2 are one shape, and a box needs none");
    assert!(sent["message"].as_str().unwrap().contains("; 2 views and 2 outlines from the side drawn now"), "{sent}");
    let f = c.file();
    assert_eq!((from_left(&f, "-K1"), device(&f, "-K1")["from_left"] == device(&f, "-K2")["from_left"]), (nosed(8000), true));
    // Turned by a quarter they are 40 high, and their size is that before the turn.
    assert_eq!(device(&f, "-K3")["size"], json!([40.0, 80.0, 70.0]));
    assert_eq!((from_left(&f, "-K3"), from_left(&f, "-K4")), (nosed(4000), block(6000, 4000)));
}

/// Through the door it is of what is before it and what is behind it; on the inside of the door it faces the plate.
#[test]
fn a_device_on_the_door_has_all_of_it_in_its_outline() {
    let mut c = Cabinet::of(with_devices(vec![door_device(1, [200.0, 500.0], SIZE), door_device(2, [400.0, 500.0], SIZE)]));
    let front = c.stand.corners("Door").0[1];
    let (lo, hi) = c.stand.corners("-K1");
    let (x, z) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
    c.stand.delete_bodies("-K1");
    let piece = |half: f64, from: f64, to: f64| ([x - half, front + from, z - half], [x + half, front + to, z + half]);
    for (name, corners) in [("knob", piece(15.0, -20.0, 0.0)), ("sleeve", piece(10.0, 0.0, 30.0)), ("block", piece(25.0, 30.0, 50.0))] {
        c.stand.insert_model("-K1", name, corners);
    }
    locate(&mut c.stand, "-K2", "door-inside");
    with_nose(&mut c, "-K2", 20.0);
    c.export();
    let f = c.file();
    let steps = json!([
        [0, 0],
        [2000, 0],
        [2000, 1500],
        [5000, 1500],
        [5000, 1000],
        [7000, 1000],
        [7000, 4000],
        [5000, 4000],
        [5000, 3500],
        [2000, 3500],
        [2000, 5000],
        [0, 5000]
    ]);
    // A silhouette has 1024 rows, so its steps are right to a pixel: 0.05 mm here.
    let of = from_left(&f, "-K1");
    let corners = |v: &Value| serde_json::from_value::<Vec<[i64; 2]>>(v.clone()).unwrap();
    let (got, want) = (corners(&of["outline"][0]["outer"]["path"]), corners(&steps));
    let is_near = got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| (0..2).all(|k| (a[k] - b[k]).abs() <= 5));
    assert!(is_near && of["size"] == json!([7000, 5000]), "the block behind, the sleeve and the knob: {of}");
    assert_eq!(
        (&device(&f, "-K2")["placement"]["face"], from_left(&f, "-K2")),
        (&json!("door-inside"), nosed(8000)),
        "right is towards the door here too"
    );
    // What is behind the door is in no view from the front, and a change of it is one of the outline alone.
    c.stand.bodies.get_mut("block").unwrap().1[1] += 5.0;
    let sent = c.export();
    assert_eq!(sent["outlines_drawn_now"], 1, "{sent}");
    assert_eq!(from_left(&c.file(), "-K1")["size"], json!([7500, 5000]));
}

#[test]
fn what_stands_on_a_wall_has_no_outline_from_the_side() {
    let mut c = Cabinet::of(sealed(on_walls()));
    c.export();
    for d in c.file()["devices"].as_array().unwrap() {
        let face = d["placement"]["face"].as_str().unwrap();
        assert_eq!(d["from_left"].is_string(), face == "plate" || face.starts_with("door"), "{face}");
    }
}

#[test]
fn a_moved_device_keeps_its_outline_and_a_changed_one_gets_another() {
    let mut c = cabinet();
    c.export();
    let was = c.file();
    c.stand.shift("-K2", [-33.333, 0.0, 12.5]);
    let sent = c.export();
    assert_eq!((&sent["views_drawn_now"], &sent["outlines_drawn_now"]), (&json!(0), &json!(0)));
    assert!(sent["message"].as_str().unwrap().contains("no shape changed"), "{sent}");
    assert_eq!(device(&c.file(), "-K2")["from_left"], device(&was, "-K2")["from_left"]);
    c.stand.bodies.get_mut("-K2 nose").unwrap().1[2] += 10.0;
    assert_eq!(c.export()["outlines_drawn_now"], 1);
    let f = c.file();
    assert_ne!(device(&f, "-K2")["from_left"], device(&was, "-K2")["from_left"]);
    assert_eq!(device(&f, "-K1")["from_left"], device(&was, "-K1")["from_left"]);
}

/// A design exported before there were outlines keeps its views, and gets its outlines once.
#[test]
fn a_design_with_views_and_no_outlines_gets_them_without_drawing_a_view_again() {
    let mut c = cabinet();
    c.export();
    let with = c.file();
    let kept = &mut c.stand.stored.as_mut().unwrap()["views"];
    kept.as_object_mut().unwrap().remove("from_left").unwrap();
    kept["views"].as_object_mut().unwrap().retain(|_, v| v.get("from_left").is_none());
    let sent = c.export();
    assert_eq!((&sent["views_drawn_now"], &sent["outlines_drawn_now"]), (&json!(0), &json!(2)));
    assert!(
        sent["message"].as_str().unwrap().contains("; 2 outlines from the side drawn now, and every other view is the one exported before"),
        "{sent}"
    );
    assert_eq!(c.file(), with);
}

#[test]
fn a_part_solidcraft_has_no_outline_of_is_exported_without_one() {
    let mut c = cabinet();
    c.no_side = true;
    let sent = c.export();
    let f = c.file();
    assert_eq!((from_left(&f, "-K1"), from_left(&f, "-K4")), (Value::Null, block(6000, 4000)));
    assert!(device(&f, "-K1")["view"].is_string());
    assert!(sent["message"].as_str().unwrap().contains("could not give the outline of -K1 from the side"), "{sent}");
}
