//! Add reference: the same steps for a wire and for a cable, To or From and the link stored as the person chose them, and
//! both changed later in Properties.

use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_model::connectivity::derive::{CableReference, cable_references};
use ecad_model::objects::aid::ReferenceDirection::{self, From, To};
use ecad_model::{Aid, AidId, CableId, Form, PageId, Pt, RepresentationId, RouteEnd, Subject};
use serde_json::{Value, json};

use crate::common::{H, id};

const SEED: u64 = 35_000;

fn click(h: &mut H, x: f64, y: f64) {
    let at = Vec2::new(x, y);
    h.s.cursor = at;
    let _ = h.s.input(Input::Point(at));
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn line(h: &mut H, points: Value) -> ecad_model::RouteId {
    id(&h.run("wire", json!({"points": points})).unwrap(), "route")
}

/// Cable -C01 across two loose lines on the first page, and a second page, which is shown.
fn cable() -> (H, [PageId; 2], CableId) {
    let mut h = H::new(SEED);
    let first = h.first_page();
    for y in [0, 5] {
        line(&mut h, json!([[0, y], [60, y]]));
    }
    let k = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 12], "tag": "C1"})).unwrap(), "cable");
    let field: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(field);
    (h, [first, field], k)
}

fn end(h: &mut H, r: RepresentationId) -> CableReference {
    cable_references(&h.doc()).into_iter().find(|x| x.reference == r).expect("the end")
}

/// What the end stores.
fn stored(h: &mut H, r: RepresentationId) -> (ReferenceDirection, Option<RepresentationId>) {
    h.doc().representations()[&r].form.cable_end().expect("a cable's end")
}

fn arrows(h: &mut H) -> Vec<(AidId, String, Option<ReferenceDirection>)> {
    let doc = h.doc();
    let of = |(id, a): (&AidId, &Aid)| match a {
        Aid::Continuation { name, direction, .. } => Some((*id, name.as_ref().map(ToString::to_string).unwrap_or_default(), *direction)),
        _ => None,
    };
    doc.aids().iter().filter_map(of).collect()
}

/// Where the arrow's point `key` is, and whether a line ends on it.
fn point(h: &mut H, a: AidId, key: &str) -> (Pt, bool) {
    let doc = h.doc();
    let (t, _) = doc.connection_points_of(a).find(|(_, p)| p.key == Some(ecad_model::PointKey::def(key))).unwrap();
    let wired = doc.routes().values().any(|r| r.ends.contains(&RouteEnd::Point(t)));
    let page = doc.representations_of(Subject::Aid(a)).next().unwrap().1.page;
    (h.connection_point_pos(page, t), wired)
}

/// Two ends of a cable stay apart until the person links them; linked, each shows the other's place.
#[test]
fn a_cables_ends_are_joined_only_by_the_link_the_person_chose() {
    let (mut h, [first, field], k) = cable();
    h.activate(first);
    let to: RepresentationId = id(&h.run("addreference", json!({"cable": k.hex(), "direction": "to", "at": [65, 3]})).unwrap(), "reference");
    h.activate(field);
    let v = h.run("addreference", json!({"cable": k.hex(), "direction": "from", "at": [20, 5]})).unwrap();
    let from: RepresentationId = id(&v, "reference");
    assert_eq!(v["orphan"], json!(true), "{v}");
    assert!(end(&mut h, to).orphan && end(&mut h, from).orphan, "neither is guessed to be the other's");
    assert_eq!((stored(&mut h, to), stored(&mut h, from)), ((To, None), (From, None)));

    let linked = h.run("setprop", json!({"reference": from.hex(), "key": "link", "value": to.hex()})).unwrap();
    assert_eq!(linked["changed"], json!(true), "{linked}");
    assert_eq!(stored(&mut h, from), (From, Some(to)));
    assert_eq!((end(&mut h, to).partners, end(&mut h, from).partners), (vec![from], vec![to]));
    assert_eq!(end(&mut h, to).text, end(&mut h, from).locator());

    h.run("setprop", json!({"reference": to.hex(), "key": "link", "value": "none"})).unwrap();
    assert!(end(&mut h, to).orphan && end(&mut h, from).orphan, "none from either end parts both");
    assert_eq!(stored(&mut h, from), (From, None));
}

/// Turning one of two linked ends turns the other: one leaves, one arrives.
#[test]
fn turning_a_cables_end_turns_the_end_it_is_linked_to() {
    let (mut h, [first, field], k) = cable();
    h.activate(first);
    let to: RepresentationId = id(&h.run("addreference", json!({"cable": k.hex(), "direction": "to", "at": [65, 3]})).unwrap(), "reference");
    h.activate(field);
    let from: RepresentationId =
        id(&h.run("addreference", json!({"cable": k.hex(), "direction": "from", "link": to.hex(), "at": [20, 5]})).unwrap(), "reference");
    let head = h.head();
    h.run("setprop", json!({"reference": to.hex(), "key": "direction", "value": "from"})).unwrap();
    assert_eq!(h.head(), head + 1, "one step to undo");
    assert_eq!((stored(&mut h, to).0, stored(&mut h, from).0), (From, To));
    assert!(!end(&mut h, to).orphan, "still linked");
    h.cmdline("u");
    assert_eq!((stored(&mut h, to).0, stored(&mut h, from).0), (To, From));
}

/// A linked end whose wires run on: linked to none, the arriving lines let go, and Undo joins them again.
#[test]
fn a_link_taken_away_parts_the_wires_that_ran_on() {
    let (mut h, [first, field], k) = cable();
    h.activate(first);
    h.run("addreference", json!({"cable": k.hex(), "direction": "to", "at": [65, 3]})).unwrap();
    h.activate(field);
    let v = h.run("addreference", json!({"cable": k.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]})).unwrap();
    let from: RepresentationId = id(&v, "reference");
    assert_eq!(v["routes"].as_array().map(Vec::len), Some(2), "{v}");
    let before = h.doc();
    let said = h.run("setprop", json!({"reference": from.hex(), "key": "link", "value": "none"})).unwrap();
    assert!(said.to_string().contains("Its wires no longer go on to"), "{said}");
    assert!(cable_references(&h.doc()).iter().all(|r| r.orphan));
    let route = ecad_model::RouteId::parse(v["routes"][0]["route"].as_str().unwrap()).unwrap();
    assert!(h.doc().routes()[&route].ends.iter().all(|e| *e == RouteEnd::Free), "its line stands loose");
    h.cmdline("u");
    assert_eq!(h.doc().cables(), before.cables());
    assert!(cable_references(&h.doc()).iter().all(|r| !r.orphan));
}

/// By hand on a wire: click it, To, Enter for the potential's name; the arrow stands on its loose end and points away.
#[test]
fn a_wire_by_hand_asks_the_same_steps_and_ends_in_an_arrow_with_its_direction() {
    let mut h = H::new(SEED + 1);
    h.points_at(&[(0.0, 0.0)]);
    line(&mut h, json!([[0, 0], [60, 0]]));
    let _ = h.s.zoom_extents();
    h.s.start("addreference").unwrap();
    assert_eq!(prompt(&h), "Click a wire, a cable or a free place, or type a cable or a name or [List]:");
    click(&mut h, 40.0, 0.0);
    assert_eq!(prompt(&h), "Does it leave here (To) or arrive here (From)? [To/From/Undo]:");
    h.s.cmdline("To").unwrap();
    assert!(prompt(&h).starts_with("Which reference does it belong with? Pick one or type a new name"), "{}", prompt(&h));
    let head = h.head();
    h.s.cmdline("24V").unwrap();
    assert_eq!(h.head(), head + 1, "the wire's end is its place: nothing more is asked");
    let made = arrows(&mut h);
    let [(a, name, direction)] = made.as_slice() else { panic!("{made:?}") };
    assert_eq!((name.as_str(), *direction), ("24V", Some(To)));
    let (tail, wired) = point(&mut h, *a, "1");
    assert!(wired && tail.dist(Pt::new(60.0, 0.0)) < 1e-6, "its tail is on the wire's end: {tail:?}");
    assert!(point(&mut h, *a, "2").0.x > 60.0, "it points away from the wire");

    // The next one, at a free place: From, and the name there is offered as a choice.
    click(&mut h, 30.0, 40.0);
    h.s.cmdline("From").unwrap();
    assert_eq!(h.s.current_prompt().unwrap().choices, ["24V"], "the reference waiting for its other end");
    h.s.input(Input::Enter).unwrap();
    assert_eq!(arrows(&mut h).iter().filter(|(_, n, d)| n == "24V" && *d == Some(From)).count(), 1);
    h.s.input(Input::Enter).unwrap();
    assert!(h.s.running.is_none(), "Enter ends");
    assert_eq!(h.doc().continuation_names().count(), 2);
}

/// Several selected wires are taken one after the other, each asked for its own name.
#[test]
fn several_selected_wires_are_taken_in_turn() {
    let mut h = H::new(SEED + 2);
    let page = h.first_page();
    h.points_at(&[(0.0, 0.0), (0.0, 10.0)]);
    let lines = [line(&mut h, json!([[0, 0], [60, 0]])), line(&mut h, json!([[0, 10], [60, 10]]))];
    let handles = lines.map(|r| h.line_handle(page, r));
    h.s.set_selection(handles.to_vec());
    h.s.start("addreference").unwrap();
    assert!(prompt(&h).starts_with("Does it leave here"), "{}", prompt(&h));
    h.s.cmdline("To").unwrap();
    h.s.cmdline("L1").unwrap();
    h.s.cmdline("L2").unwrap();
    let mut names: Vec<String> = arrows(&mut h).into_iter().map(|(_, n, _)| n).collect();
    names.sort();
    assert_eq!(names, ["L1", "L2"]);
}

/// Turning an arrow keeps its wire where it is: the wire meets the other point, and the arrow lies the other way.
#[test]
fn turning_an_arrow_keeps_its_wire_in_place() {
    let mut h = H::new(SEED + 3);
    h.points_at(&[(0.0, 0.0)]);
    let wire = line(&mut h, json!([[0, 0], [60, 0]]));
    let v = h.run("addreference", json!({"name": "24V", "direction": "to", "at": [60, 0]})).unwrap();
    let a: AidId = id(&v, "arrow");
    let ends = h.doc().routes()[&wire].end_points();
    h.run("setprop", json!({"aids": [a.hex()], "key": "direction", "value": "from"})).unwrap();
    assert_eq!(arrows(&mut h)[0].2, Some(From));
    let ((tail, tail_wired), (tip, tip_wired)) = (point(&mut h, a, "1"), point(&mut h, a, "2"));
    assert!(tip_wired && !tail_wired, "the wire meets the head");
    assert!(tip.dist(Pt::new(60.0, 0.0)) < 1e-6 && tail.x > 60.0, "{tip:?} {tail:?}");
    assert_eq!(h.doc().routes()[&wire].end_points(), ends, "the wire has not moved");
    h.run("setprop", json!({"aids": [a.hex()], "key": "direction", "value": "to"})).unwrap();
    assert!(point(&mut h, a, "1").1 && point(&mut h, a, "1").0.dist(Pt::new(60.0, 0.0)) < 1e-6, "and back");
}

/// Direction and link are kept by the file, and Properties shows them with the ends that can be chosen.
#[test]
fn direction_and_link_are_kept_and_shown_in_properties() {
    let (mut h, [first, field], k) = cable();
    h.activate(first);
    let to: RepresentationId = id(&h.run("addreference", json!({"cable": k.hex(), "direction": "to", "at": [65, 3]})).unwrap(), "reference");
    h.activate(field);
    let from: RepresentationId = id(&h.run("addreference", json!({"cable": k.hex(), "direction": "from", "at": [20, 5]})).unwrap(), "reference");
    let section = ecad_electrical::properties::reference_section(&h.doc(), from);
    let row = |key: &str| section.rows.iter().find(|r| r.key == key).unwrap_or_else(|| panic!("{key}: {:?}", section.rows)).clone();
    assert_eq!((row("direction").label.as_str(), row("direction").value.as_str()), ("Direction", "From"));
    assert_eq!(row("direction").choices, ["To", "From"]);
    let words = format!("{}  page 1", end(&mut h, to).locator());
    let link = row("link");
    assert_eq!(link.label, "Linked to");
    assert!(link.choices.iter().any(|c| c == "none") && link.choices.iter().any(|c| c.starts_with(&words)), "{words}: {link:?}");
    h.run("setprop", json!({"reference": from.hex(), "key": "link", "value": to.hex()})).unwrap();
    let doc = h.doc();
    let records = ecad_file::records::Representation::from(&doc.representations()[&from]);
    let text = serde_json::to_string(&records).unwrap();
    assert!(text.contains(r#""cable_end":{"direction":"from","link":""#), "{text}");
    assert!(matches!(doc.representations()[&to].form, Form::CableEnd { link: None, .. }), "the link stands once, on the end that was given it");
}
