//! The panel drawing file: the reference's example read into typed values, its fingerprint and names, what a project says to it,
//! and every reason a file is refused for.

use ecad_electrical::panel::drawing_file::{
    self, DrawingFile, Drawn, DrawnRunKind, LeftOutWhy, MAX_BYTES, MAX_ENTRIES, MAX_VIEWS, Origin, fingerprint,
};
use ecad_electrical::panel::part_view::PartView;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{Axis, CutOutShape, Face, FacePt, PanelItemKind, PlateUse, QuarterTurn, RailProfile, Size2, Size3, TrunkingStyle};
use ecad_model::{DeviceId, Document, EnclosureId, PanelItem, PanelItemId, ProjectId};
use serde_json::{Value, json};

const PROJECT: ProjectId = ProjectId(0x01);
const ENC: EnclosureId = EnclosureId(0x20);
const RAIL: PanelItemId = PanelItemId(0x40);
const K01: DeviceId = DeviceId(0x51);
const X1: DeviceId = DeviceId(0x54);
/// In 3D as a stand-in, with no size.
const T01: DeviceId = DeviceId(0x57);

/// The reference's example as it stands there.
fn example_text() -> String {
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/reference/panel-drawing.md")).unwrap();
    let after = doc.split("<!-- panel drawing example -->").nth(1).expect("the doc marks its example");
    after.split("```json\n").nth(1).and_then(|s| s.split("```").next()).expect("its example").to_string()
}

fn example() -> Value {
    serde_json::from_str(&example_text()).unwrap()
}

/// The example changed by `f`, with the fingerprint of what it holds then, so the change alone is what a refusal is for.
fn with(f: impl FnOnce(&mut Value)) -> Value {
    let mut v = example();
    f(&mut v);
    if let Ok(right) = fingerprint(v.to_string().as_bytes()) {
        v["fingerprint"] = json!(right.0);
    }
    v
}

/// The example with the view of `owner` (`devices/0`) changed by `f` and named again wherever it is named.
fn redrawn(owner: &str, f: impl FnOnce(&mut Value)) -> Value {
    with(|v| {
        let old = v.pointer(&format!("/{owner}/view")).unwrap().as_str().unwrap().to_string();
        let mut view = v["views"].as_object_mut().unwrap().remove(&old).unwrap();
        f(&mut view);
        let new = PartView::read(&view.to_string()).map_or(old, |p| p.name().hex());
        *v.pointer_mut(&format!("/{owner}/view")).unwrap() = json!(new);
        v["views"][&new] = view;
    })
}

fn read(v: &Value) -> Result<DrawingFile, String> {
    drawing_file::read(v.to_string().as_bytes()).map_err(|e| e.to_string())
}

/// `v` refused in one sentence of its own that says `words`.
fn refused(what: &str, bytes: &[u8], words: &str) {
    let e = drawing_file::read(bytes).expect_err(what).to_string();
    assert!(e.starts_with("The drawing from 3D cannot be used: ") && e.ends_with('.') && e.contains(words), "{what}: {e}");
    assert!(e.chars().count() < 450 && !e.contains('\n'), "{what}: {e}");
}

#[test]
fn the_reference_example_reads_into_typed_values() {
    let f = drawing_file::read(example_text().as_bytes()).unwrap();
    assert_eq!((f.project, f.enclosure.id), (PROJECT, ENC));
    assert_eq!(f.made_by.as_ref().map(|t| t.as_str()), Some("A 3D program 1.0"));
    assert_eq!((f.enclosure.size, f.enclosure.size_from), (Size3::new(600.0, 800.0, 250.0), Origin::Measured));
    assert_eq!((f.enclosure.plate.size, f.enclosure.door), (Size2::new(530.0, 730.0), None));
    assert_eq!(f.views[&f.enclosure.plate.view].outline().next().unwrap().holes().count(), 4);

    let rail = &f.runs[&RAIL];
    assert_eq!(rail.kind, DrawnRunKind::Rail(Some(RailProfile::Ts35x7_5)));
    assert_eq!(rail.agreed, Some(rail.place));
    assert_eq!((rail.place.from, rail.place.axis, rail.length), (FacePt::new(40.0, 600.0), Axis::Horizontal, Mm(450.0)));
    let trunking = f.runs.values().find(|r| r.agreed.is_none()).unwrap();
    assert_eq!(trunking.kind, DrawnRunKind::Trunking(Some(TrunkingStyle::Slotted)));

    let k = &f.devices[&K01];
    let stands = k.stands.unwrap();
    let shape = stands.shape.unwrap();
    assert_eq!((stands.place.at, stands.place.turn, stands.rail), (FacePt::new(102.5, 596.5), QuarterTurn::R0, Some(RAIL)));
    assert_eq!((shape.front, shape.size, shape.drawn), (Mm(82.5), Size3::new(45.0, 90.0, 75.0), Drawn::Detailed));
    assert_eq!(k.agreed.unwrap().at, FacePt::new(62.5, 600.0));
    assert_eq!(f.views[&shape.view].lines().count(), 7);
    let from_left = &f.views[&shape.from_left.unwrap()];
    assert_eq!((from_left.size(), from_left.lines().count()), ([7500, 9000], 0), "as deep as it is, as high as it stands");
    let x = f.devices[&X1].stands.unwrap().shape.unwrap();
    assert_eq!((x.size_from, x.drawn), (Origin::WorkedOut, Drawn::TooHeavy));
    let t = &f.devices[&T01];
    assert_eq!((t.exported_size, t.stands.unwrap().place.at, t.stands.unwrap().shape), (None, FacePt::new(300.0, 600.0), None), "a stand-in");
    assert_eq!(f.left_out[0].why, LeftOutWhy::NoDevice);
}

/// The fingerprint is that of the content: not of `made_by`, of the layout of the text or the order of its keys, but of every
/// value and every view.
#[test]
fn the_fingerprint_is_the_contents() {
    let text = example_text();
    let right = fingerprint(text.as_bytes()).unwrap();
    assert_eq!(example()["fingerprint"], json!(right.0));
    // `Value` writes with no space.
    let by = with(|v| v["made_by"] = Value::Null);
    assert_eq!(by["fingerprint"], json!(right.0));
    assert_eq!(read(&by).unwrap().fingerprint, right);
    let whole = text.replace("450.0", "450");
    assert_ne!(whole, text);
    assert_eq!(fingerprint(whole.as_bytes()).unwrap(), right, "a length written without its point is the same length");
    for changed in [
        with(|v| v["devices"][0]["front"] = json!(82.501)),
        with(|v| v["left_out"][0]["name"] = json!("Earth rail")),
        with(|v| v["runs"][0]["profile"] = Value::Null),
        redrawn("devices/0", |view| view["lines"][0] = json!({ "line": [0, 0, 1, 1] })),
    ] {
        assert_ne!(changed["fingerprint"], json!(right.0));
        read(&changed).unwrap();
    }
}

/// What is `null`, or stands on a wall, is taken as it is.
#[test]
fn what_is_not_known_is_no_reason_to_refuse() {
    let f = read(&with(|v| {
        v["runs"][0]["profile"] = Value::Null;
        v["runs"][1]["style"] = Value::Null;
        v["devices"][0]["tag"] = Value::Null;
        put_on(v, "left-inside");
        v["devices"][0]["front"] = json!(-3.5);
        v["cut_outs"] = json!([cut_out(0x60, json!({ "round": 22.5 })), cut_out(0x61, json!({ "rect": [92, 45] }))]);
    }))
    .unwrap();
    assert_eq!(f.runs[&RAIL].kind, DrawnRunKind::Rail(None));
    assert!(f.runs.values().any(|r| r.kind == DrawnRunKind::Trunking(None)));
    let k = &f.devices[&K01];
    assert_eq!((&k.tag, k.stands.unwrap().place.face, k.stands.unwrap().shape.unwrap().front), (&None, Face::LeftInside, Mm(-3.5)));
    assert_eq!(f.cut_outs[&PanelItemId(0x60)].shape, CutOutShape::Round { diameter: Mm(22.5) });
    assert_eq!(f.cut_outs[&PanelItemId(0x61)].shape, CutOutShape::Rect { width: Mm(92.0), height: Mm(45.0) });
}

/// Puts -K01 on `face`, off its rail; on a wall it has no outline from the left.
fn put_on(v: &mut Value, face: &str) {
    v["devices"][0]["placement"]["face"] = json!(face);
    v["devices"][0]["placement"]["rail"] = Value::Null;
    if face != "plate" && !face.starts_with("door-") {
        let name = v["devices"][0]["from_left"].take();
        v["views"].as_object_mut().unwrap().remove(name.as_str().unwrap());
    }
}

fn cut_out(id: u128, shape: Value) -> Value {
    json!({ "id": format!("pni-{id:032x}"), "enclosure": format!("enc-{:032x}", ENC.0), "face": "door-outside", "at": [100.0, 700.0], "shape": shape, "agreed": null })
}

fn plate(id: u128) -> Value {
    let part = json!({ "manufacturer": null, "manufacturer_part_no": null });
    json!({ "id": format!("pni-{id:032x}"), "enclosure": format!("enc-{:032x}", ENC.0), "use": "gland", "face": "bottom-outside",
        "at": [300.0, 125.0], "size": [200.0, 100.0], "part": part, "agreed": { "face": "bottom-outside", "at": [310.0, 125.0] } })
}

/// Every face ECAD has is one of the file's, by the same word, and a fitted plate and the room are read as they are written.
#[test]
fn the_twelve_faces_a_fitted_plate_and_the_room_are_read() {
    use ecad_model::Word;
    for face in Face::ALL {
        let f = read(&with(|v| put_on(v, face.word())));
        assert_eq!(f.unwrap().devices[&K01].stands.unwrap().place.face, *face);
    }
    let f = read(&with(|v| {
        v["fitted_plates"] = json!([plate(0x70)]);
        v["enclosure"]["room"] = json!(180.5);
    }))
    .unwrap();
    let p = &f.fitted_plates[&PanelItemId(0x70)];
    assert_eq!(
        (p.place.face, p.place.at, p.usage, p.size),
        (Face::BottomOutside, FacePt::new(300.0, 125.0), PlateUse::Gland, Size2::new(200.0, 100.0))
    );
    assert_eq!((p.agreed.unwrap().at, f.enclosure.room), (FacePt::new(310.0, 125.0), Some(Mm(180.5))));
    let room = |v: Value| with(|x| x["enclosure"]["room"] = v);
    assert_eq!(read(&room(Value::Null)).unwrap().enclosure.room, None);
    refused("a room of nothing", room(json!(0)).to_string().as_bytes(), "the room from the plate to the door has a size");
}

/// Takes the device `i` out of the 3D design: all it says of standing there is `null`, and its view goes.
fn unplace(v: &mut Value, i: usize) {
    for key in ["view", "from_left"] {
        let view = v["devices"][i][key].as_str().unwrap().to_string();
        v["views"].as_object_mut().unwrap().remove(&view);
    }
    for key in ["placement", "from_left", "front", "size", "size_from", "drawn", "view"] {
        v["devices"][i][key] = Value::Null;
    }
}

#[test]
fn a_component_left_out_names_its_device() {
    let device = format!("cmp-{:032x}", K01.0);
    let left = |why: &str, device: Value| json!([{ "name": "Contactor", "why": why, "device": device }]);
    for (word, want) in
        [("used_twice", LeftOutWhy::UsedTwice(K01)), ("behind_door", LeftOutWhy::BehindDoor(K01)), ("off_face", LeftOutWhy::OffFace(Some(K01)))]
    {
        let f = read(&with(|v| {
            unplace(v, 0);
            v["left_out"] = left(word, json!(device));
        }))
        .unwrap();
        assert_eq!((f.left_out[0].why, f.devices[&K01].stands), (want, None));
    }
    assert_eq!(read(&with(|v| v["left_out"] = left("off_face", Value::Null))).unwrap().left_out[0].why, LeftOutWhy::OffFace(None));
    for (what, why, device, words) in [
        ("a device of no device", "no_device", json!(device), "Contactor is left out for having no device, and names one"),
        ("used twice, no device", "used_twice", Value::Null, "names none"),
        ("behind the door, no device", "behind_door", Value::Null, "names none"),
    ] {
        let v = with(|v| {
            unplace(v, 0);
            v["left_out"] = left(why, device);
        });
        refused(what, v.to_string().as_bytes(), words);
    }
    let both = with(|v| v["left_out"] = left("used_twice", json!(device)));
    refused("left out and placed", both.to_string().as_bytes(), "Contactor is left out and its device is placed");
}

/// Two components of one device's shape may share a view.
#[test]
fn a_view_may_be_shared() {
    let f = read(&with(|v| {
        let mut d = v["devices"][0].clone();
        d["id"] = json!(format!("cmp-{:032x}", 0x99));
        v["devices"].as_array_mut().unwrap().push(d);
    }))
    .unwrap();
    assert_eq!(f.devices[&DeviceId(0x99)].stands.unwrap().shape.unwrap().view, f.devices[&K01].stands.unwrap().shape.unwrap().view);
}

#[test]
fn a_file_with_something_wrong_is_refused_in_words() {
    let other = format!("enc-{:032x}", 0x21);
    let cases: Vec<(&str, Value, &str)> = vec![
        ("another format", with(|v| v["format"] = json!("ecad.panel-exchange")), "its format is not `ecad.panel-drawing`"),
        ("an older version", with(|v| v["version"] = json!(4)), "it is version 4 and only version 5 is read: draw the panel again in 3D"),
        ("a newer version", with(|v| v["version"] = json!(6)), "only version 5 is read"),
        ("a version in text", with(|v| v["version"] = json!("5")), "only version 5 is read"),
        ("a key not known", with(|v| v["devices"][0]["colour"] = json!("red")), "unknown field `colour`"),
        ("a key missing", with(|v| drop(v.as_object_mut().unwrap().remove("drawing_taken"))), "missing field `drawing_taken`"),
        ("a device's key missing", with(|v| drop(v["devices"][0].as_object_mut().unwrap().remove("agreed"))), "missing field `agreed`"),
        (
            "a part's key missing",
            with(|v| drop(v["runs"][0]["part"].as_object_mut().unwrap().remove("manufacturer"))),
            "missing field `manufacturer`",
        ),
        ("a face not known", with(|v| v["devices"][0]["placement"]["face"] = json!("door")), "`door`"),
        ("an axis not written as it is", with(|v| v["runs"][0]["axis"] = json!("Horizontal")), "`Horizontal` (allowed: horizontal, vertical)"),
        ("a profile not known", with(|v| v["runs"][0]["profile"] = json!("ts32")), "`ts32`"),
        ("a style not known", with(|v| v["runs"][1]["style"] = json!("round")), "`round`"),
        ("a reason not known", with(|v| v["left_out"][0]["why"] = json!("lost")), "`lost`"),
        ("a way of drawing not known", with(|v| v["devices"][0]["drawn"] = json!("sketch")), "`sketch`"),
        ("a rail with a style", with(|v| v["runs"][0]["style"] = json!("slotted")), "must have a `profile`"),
        ("a rail with no profile", with(|v| drop(v["runs"][0].as_object_mut().unwrap().remove("profile"))), "must have a `profile`"),
        ("trunking with no style", with(|v| drop(v["runs"][1].as_object_mut().unwrap().remove("style"))), "must have a `style`"),
        ("not a project's id", with(|v| v["project"] = json!("prj-1")), "`prj-1` is not a project's id"),
        ("not an enclosure's id", with(|v| v["enclosure"]["id"] = json!("CP1")), "`CP1` is not an enclosure's id"),
        ("not a location's id", with(|v| v["devices"][0]["location"]["id"] = json!("+CP1")), "`+CP1` is not a location's id"),
        ("not a device's id", with(|v| v["devices"][0]["id"] = json!("dev-1")), "`dev-1` is not a device's id"),
        ("not a run's id", with(|v| v["runs"][0]["id"] = json!("rail 1")), "`rail 1` is not a run's id"),
        (
            "not a cut-out's id",
            with(|v| {
                v["cut_outs"] =
                    json!([{ "id": "hole", "enclosure": other, "face": "door-outside", "at": [1, 1], "shape": { "round": 5 }, "agreed": null }])
            }),
            "`hole` is not a cut-out's id",
        ),
        ("a left-out device's id", with(|v| v["left_out"][0]["device"] = json!("K01")), "`K01` is not a device's id"),
        ("built from no fingerprint", with(|v| v["built_from"] = json!("9f2c")), "its built_from is not 64"),
        ("took no fingerprint", with(|v| v["drawing_taken"] = json!("A".repeat(64))), "its drawing_taken is not 64"),
        ("a device of another enclosure", with(|v| v["devices"][0]["enclosure"] = json!(other)), "-K01 is in another enclosure"),
        (
            "a run of another enclosure",
            with(|v| v["runs"][0]["enclosure"] = json!(other)),
            "rail pni-00000000000000000000000000000040 is in another enclosure",
        ),
        (
            "a cut-out of another enclosure",
            with(|v| {
                v["cut_outs"] = json!([cut_out(0x60, json!({ "round": 5 }))]);
                v["cut_outs"][0]["enclosure"] = json!(other);
            }),
            "cut-out pni-00000000000000000000000000000060 is in another enclosure",
        ),
        (
            "a device twice",
            with(|v| {
                let d = v["devices"][0].clone();
                v["devices"].as_array_mut().unwrap().push(d);
            }),
            "-K01 is given twice",
        ),
        (
            "a run twice",
            with(|v| {
                let r = v["runs"][1].clone();
                v["runs"].as_array_mut().unwrap().push(r);
            }),
            "trunking pni-7d1f0c52b6a94e0f8f2f3a61c0de9b14 is given twice",
        ),
        ("a cut-out with a run's id", with(|v| v["cut_outs"] = json!([cut_out(RAIL.0, json!({ "round": 5 }))])), "is given twice"),
        (
            "not a fitted plate's id",
            with(|v| (v["fitted_plates"] = json!([plate(1)]), v["fitted_plates"][0]["id"] = json!("plate")).0),
            "`plate` is not a fitted plate's id",
        ),
        ("a use not known", with(|v| (v["fitted_plates"] = json!([plate(1)]), v["fitted_plates"][0]["use"] = json!("blind")).0), "`blind`"),
        ("a fitted plate twice", with(|v| v["fitted_plates"] = json!([plate(1), plate(1)])), "is given twice"),
        ("a fitted plate with a run's id", with(|v| v["fitted_plates"] = json!([plate(RAIL.0)])), "is given twice"),
        (
            "a fitted plate of another enclosure",
            with(|v| (v["fitted_plates"] = json!([plate(1)]), v["fitted_plates"][0]["enclosure"] = json!(other)).0),
            "is in another enclosure",
        ),
        (
            "a fitted plate of nothing",
            with(|v| (v["fitted_plates"] = json!([plate(1)]), v["fitted_plates"][0]["size"] = json!([0, 5])).0),
            "has a size that is not more than 0",
        ),
        ("a rail not there", with(|v| v["devices"][0]["placement"]["rail"] = json!(format!("pni-{:032x}", 0x77))), "-K01 is on `pni-"),
        (
            "a trunking for a rail",
            with(|v| v["devices"][0]["placement"]["rail"] = v["runs"][1]["id"].clone()),
            "not a rail of the file on the same face",
        ),
        ("a rail on another face", with(|v| v["devices"][0]["placement"]["face"] = json!("door-outside")), "not a rail of the file on the same face"),
        ("a turn between", with(|v| v["devices"][0]["placement"]["turn"] = json!(45)), "-K01 is turned by 45 degrees"),
        ("an agreed turn between", with(|v| v["devices"][0]["agreed"]["turn"] = json!(360)), "-K01 is turned by 360 degrees"),
        ("a device half there", with(|v| v["devices"][0]["front"] = Value::Null), "-K01 must have all of front, size"),
        ("a stand-in with a size", with(|v| v["devices"][2]["size"] = json!([50.0, 50.0, 50.0])), "-T01 must have all of front, size"),
        ("a stand-in with a view", with(|v| v["devices"][2]["view"] = v["devices"][0]["view"].clone()), "-T01 must have all of front, size"),
        (
            "a size of a device that is nowhere",
            with(|v| (v["devices"][2]["placement"], v["devices"][2]["front"]) = (Value::Null, json!(50.0))),
            "-T01 has no placement",
        ),
        ("a place too far", with(|v| v["devices"][0]["placement"]["at"][0] = json!(100_000.5)), "-K01 has a place that is not within 100 m"),
        ("an agreed place too far", with(|v| v["devices"][0]["agreed"]["at"][1] = json!(-1e300)), "-K01 has a place that is not within 100 m"),
        ("a front too far", with(|v| v["devices"][0]["front"] = json!(1e6)), "-K01 has a place that is not within 100 m"),
        ("a run too far", with(|v| v["runs"][0]["from"][0] = json!(1e6)), "has a place that is not within 100 m"),
        (
            "a cut-out too far",
            with(|v| {
                v["cut_outs"] = json!([cut_out(0x60, json!({ "round": 5 }))]);
                v["cut_outs"][0]["at"] = json!([0, 1e6]);
            }),
            "cut-out pni-00000000000000000000000000000060 has a place",
        ),
        ("a device of no depth", with(|v| v["devices"][0]["size"][2] = json!(0)), "-K01 has a size that is not more than 0"),
        ("an exported size below 0", with(|v| v["devices"][0]["exported_size"][0] = json!(-45)), "-K01 has a size that is not more than 0"),
        ("a run of no length", with(|v| v["runs"][0]["length"] = json!(0)), "has a size that is not more than 0"),
        ("a run too long", with(|v| v["runs"][0]["length"] = json!(100_001)), "at most 100 m"),
        ("a round hole of nothing", with(|v| v["cut_outs"] = json!([cut_out(0x60, json!({ "round": 0 }))])), "has a size that is not more than 0"),
        (
            "a square hole of nothing",
            with(|v| v["cut_outs"] = json!([cut_out(0x60, json!({ "rect": [5, 0] }))])),
            "has a size that is not more than 0",
        ),
        ("an enclosure of no height", with(|v| v["enclosure"]["size"][1] = json!(0)), "the enclosure has a size"),
        ("a plate of no height", with(|v| v["enclosure"]["plate"]["size"][1] = json!(0)), "the plate has a size"),
        ("a text too long", with(|v| v["left_out"][0]["name"] = json!("K".repeat(257))), "longer than 256 characters"),
        ("a text of nothing", with(|v| v["devices"][0]["tag"] = json!("")), "the text is empty"),
        (
            "a view named and not there",
            with(|v| drop(v["views"].as_object_mut().unwrap().remove("ca937815259eb0d6216be4a87e855333d92e2b979f60a3a61fa10e5324d551ac"))),
            "the view of -K01 is not in the file",
        ),
        (
            "a view nothing has",
            with(|v| v["views"]["0".repeat(64)] = v["views"]["6a0e98785ecc5a7deb10640836d84168fc582daf8ab2896af3060dbd6bcfbff7"].clone()),
            "nothing in it has the view `000000000000…`",
        ),
        (
            "a view under another's name",
            with(|v| {
                v["views"]["0".repeat(64)] = v["views"]["6a0e98785ecc5a7deb10640836d84168fc582daf8ab2896af3060dbd6bcfbff7"].clone();
                v["devices"][0]["view"] = json!("0".repeat(64));
            }),
            "the view of -K01 is not the one its name was made from",
        ),
        (
            "a name in capitals",
            with(|v| {
                let name = v["devices"][1]["view"].as_str().unwrap().to_string();
                let view = v["views"].as_object_mut().unwrap().remove(&name).unwrap();
                v["views"][name.to_uppercase()] = view;
                v["devices"][1]["view"] = json!(name.to_uppercase());
            }),
            "the view of -X1 is not the one its name was made from",
        ),
        ("a view of another size", with(|v| v["devices"][0]["size"] = json!([45.2, 90, 75])), "the view of -K01 is not of its size"),
        ("an outline of another depth", with(|v| v["devices"][0]["size"] = json!([45, 90, 76])), "the view of -K01 from the left is not of its size"),
        (
            "an outline of one that lies",
            with(|v| v["devices"][0]["placement"]["turn"] = json!(90)),
            "the view of -K01 from the left is not of its size",
        ),
        (
            "an outline on a wall",
            with(|v| (v["devices"][0]["placement"]["rail"], v["devices"][0]["placement"]["face"]) = (Value::Null, json!("left-inside"))),
            "-K01 is on neither the plate nor the door, so it must have no from_left",
        ),
        (
            "an outline of a stand-in",
            with(|v| v["devices"][2]["from_left"] = v["devices"][0]["from_left"].clone()),
            "-T01 has no size, so it must have no from_left",
        ),
        ("an outline that is not there", with(|v| v["devices"][0]["from_left"] = json!("0".repeat(64))), "nothing in it has the view"),
        ("a plate's view of another size", with(|v| v["enclosure"]["plate"]["size"] = json!([530, 740])), "the view of the plate is not of its size"),
        (
            "a point outside its box",
            redrawn("devices/0", |v| v["lines"][0] = json!({ "line": [0, 0, 4501, 0] })),
            "the view of -K01 has a point outside its box",
        ),
        (
            "a plate with no area",
            redrawn("enclosure/plate", |v| v["outline"][0]["outer"] = json!({ "path": [[0, 0], [5, 0]] })),
            "the view of the plate has a boundary with no area",
        ),
        ("a view with a key not known", redrawn("devices/1", |v| v["colour"] = json!(1)), "the view of -X1 is not written as a view is"),
        (
            "content that is not its fingerprint's",
            {
                let mut v = example();
                v["devices"][0]["front"] = json!(82.6);
                v
            },
            "its fingerprint is not that of what it holds",
        ),
    ];
    for (what, v, words) in cases {
        refused(what, v.to_string().as_bytes(), words);
    }
}

/// The door is read as the plate is.
#[test]
fn a_door_is_read_and_checked() {
    let door = |size: Value| {
        with(move |v| {
            let view = v["enclosure"]["plate"]["view"].clone();
            v["enclosure"]["door"] = json!({ "size": size, "view": view });
        })
    };
    assert_eq!(read(&door(json!([530, 730]))).unwrap().enclosure.door.unwrap().size, Size2::new(530.0, 730.0));
    refused("a door of another size", door(json!([600, 800])).to_string().as_bytes(), "the view of the door is not of its size");
}

/// Texts no writer of the format makes: each is refused in words, whatever is in it.
#[test]
fn a_hostile_text_is_refused_in_words() {
    let text = example_text();
    let twice = |key: &str| text.replacen(&format!("\"{key}\""), &format!("\"{key}\": null, \"{key}\""), 1);
    let view = "\"ca937815259eb0d6216be4a87e855333d92e2b979f60a3a61fa10e5324d551ac\": {";
    let again = text.replacen(view, &format!("{view} \"lines\": [], \"outline\": [], \"size\": [1, 1] }}, {view}"), 1);
    let deep = |open: &str| text.replacen("\"cut_outs\": []", &format!("\"cut_outs\": {}", open.repeat(200_000)), 1);
    let mut broken = text.clone().into_bytes();
    let at = text.find("Earth bar").unwrap();
    broken[at] = 0xff;
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        ("nothing", Vec::new(), "it ends too soon, so the 3D program may still be writing it"),
        ("half a file", text.as_bytes()[..text.len() / 2].to_vec(), "it ends too soon"),
        ("not JSON", b"{ format }".to_vec(), "line 1"),
        ("a list", b"[]".to_vec(), "cannot be used"),
        ("null", b"null".to_vec(), "cannot be used"),
        ("broken UTF-8", broken, "it is not UTF-8 text"),
        ("half a character", text.replacen("Earth", "\\ud800", 1).into_bytes(), "cannot be used"),
        ("more after the end", format!("{text}{text}").into_bytes(), "trailing characters"),
        ("a key twice", twice("made_by").into_bytes(), "duplicate field `made_by`"),
        ("a device's key twice", twice("tag").into_bytes(), "duplicate field `tag`"),
        ("the version twice", twice("version").into_bytes(), "duplicate field `version`"),
        ("a view twice", again.into_bytes(), "the view of -K01"),
        ("lists in lists", deep("[").into_bytes(), "cannot be used"),
        ("objects in objects", deep("{\"a\":").into_bytes(), "cannot be used"),
        ("a number past any", text.replacen("82.5", "1e400", 1).into_bytes(), "number out of range"),
        ("not a number", text.replacen("82.5", "NaN", 1).into_bytes(), "cannot be used"),
        ("a turn past any", text.replacen("\"turn\": 0", "\"turn\": 99999999999999999999", 1).into_bytes(), "cannot be used"),
        ("a turn below 0", text.replacen("\"turn\": 0", "\"turn\": -90", 1).into_bytes(), "cannot be used"),
        ("a name of a million letters", text.replacen("Earth bar", &"x".repeat(1_000_000), 1).into_bytes(), "cannot be used"),
    ];
    for (what, bytes, words) in cases {
        refused(what, &bytes, words);
    }
}

#[test]
fn a_file_over_a_limit_is_refused() {
    let many = |key: &str, n: usize, one: &dyn Fn(usize) -> Value| with(|v| v[key] = Value::Array((0..n).map(one).collect()));
    let e = example();
    let device = |i: usize| {
        let mut d = e["devices"][0].clone();
        d["id"] = json!(format!("cmp-{i:032x}"));
        d["placement"]["rail"] = Value::Null;
        d
    };
    let run = |i: usize| {
        let mut r = e["runs"][0].clone();
        r["id"] = json!(format!("pni-{:032x}", i + 0x40));
        r
    };
    let hole = |i: usize| cut_out(0x10_0000 + i as u128, json!({ "round": 5 }));
    let left = |_: usize| e["left_out"][0].clone();
    let fitted = |i: usize| plate(0x20_0000 + i as u128);
    let kinds: [(&str, &dyn Fn(usize) -> Value, &str); 5] = [
        ("devices", &device, "devices"),
        ("runs", &run, "runs"),
        ("cut_outs", &hole, "cut-outs"),
        ("fitted_plates", &fitted, "fitted plates"),
        ("left_out", &left, "components left out"),
    ];
    for (key, one, words) in kinds {
        let mut most = many(key, MAX_ENTRIES, one);
        if key == "devices" {
            // The second device's views have gone with it.
            for view in ["view", "from_left"] {
                most["views"].as_object_mut().unwrap().remove(e["devices"][1][view].as_str().unwrap());
            }
            most["fingerprint"] = json!(fingerprint(most.to_string().as_bytes()).unwrap().0);
        }
        read(&most).unwrap_or_else(|e| panic!("{key}: {e}"));
        refused(key, many(key, MAX_ENTRIES + 1, one).to_string().as_bytes(), &format!("it has more than {MAX_ENTRIES} {words}"));
    }
    // Devices enough for a view each: two of each device of the example, the plate's and one for each of the others.
    let views = |n: usize| {
        with(|v| {
            for i in 0..n - 5 {
                let mut d = device(i + 0x100);
                let view = json!({ "size": [4500, 9000], "lines": [{ "line": [0, 0, 1, i] }], "outline": [{ "holes": [], "outer": { "circle": [2250, 4500, 9] } }] });
                let name = PartView::read(&view.to_string()).unwrap().name().hex();
                d["view"] = json!(name);
                v["devices"].as_array_mut().unwrap().push(d);
                v["views"][name] = view;
            }
        })
    };
    assert_eq!(read(&views(MAX_VIEWS)).unwrap().views.len(), MAX_VIEWS);
    refused("views", views(MAX_VIEWS + 1).to_string().as_bytes(), "it has more than 2000 views");
    let text = example_text();
    let padded = |n: usize| format!("{}{text}", " ".repeat(n - text.len()));
    assert!(drawing_file::read(padded(MAX_BYTES).as_bytes()).is_ok());
    refused("bytes", padded(MAX_BYTES + 1).as_bytes(), "it is larger than 64 MiB");
    let wide = redrawn("devices/0", |v| v["lines"] = Value::Array((0..20_000).map(|i| json!({ "line": [0, 0, 1, i % 9000] })).collect()));
    refused("a view's shapes", wide.to_string().as_bytes(), "the view of -K01 has more than 20000 shapes");
}

/// A project whose panel has rail [`RAIL`] in enclosure `at`, or `kind` under its id.
fn project(at: EnclosureId, kind: PanelItemKind) -> Document {
    let mut doc = Document::default();
    doc.edit_parts(|p| {
        p.panel_items.insert(RAIL, PanelItem { enclosure: at, face: Face::Plate, kind, note: None, plate: None, in_3d: None });
    });
    doc
}

#[test]
fn a_file_for_something_else_is_refused() {
    let rail = || PanelItemKind::Rail {
        from: FacePt::new(0.0, 0.0),
        length: Mm(100.0),
        axis: Axis::Vertical,
        profile: RailProfile::Ts15,
        part: Default::default(),
    };
    let hole = || PanelItemKind::CutOut { at: FacePt::new(5.0, 5.0), shape: CutOutShape::Round { diameter: Mm(5.0) } };
    let other = EnclosureId(0x21);
    let f = read(&example()).unwrap();
    f.check_for(&project(ENC, rail()), PROJECT, ENC).unwrap();
    f.check_for(&Document::default(), PROJECT, ENC).unwrap();
    let with_hole = read(&with(|v| {
        v["runs"].as_array_mut().unwrap().remove(0);
        v["cut_outs"] = json!([cut_out(RAIL.0, json!({ "round": 5 }))]);
        for d in v["devices"].as_array_mut().unwrap() {
            d["placement"]["rail"] = Value::Null;
        }
    }))
    .unwrap();
    with_hole.check_for(&project(ENC, hole()), PROJECT, ENC).unwrap();
    let cases = [
        ("another project", f.check_for(&project(ENC, rail()), ProjectId(2), ENC), "it was made for another project"),
        ("another enclosure", f.check_for(&project(ENC, rail()), PROJECT, other), "it was made for another enclosure, +CP1"),
        ("a rail's id that is a hole's", f.check_for(&project(ENC, hole()), PROJECT, ENC), "is already something else in ECAD"),
        ("a rail's id in another enclosure", f.check_for(&project(other, rail()), PROJECT, ENC), "is already something else in ECAD"),
        ("a hole's id that is a rail's", with_hole.check_for(&project(ENC, rail()), PROJECT, ENC), "is already something else in ECAD"),
    ];
    for (what, result, words) in cases {
        let e = result.expect_err(what).to_string();
        assert!(e.starts_with("The drawing from 3D cannot be used: ") && e.contains(words), "{what}: {e}");
    }
}
