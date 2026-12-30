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

/// One end by hand is one click: on a wire its arrow stands on the loose end, the way the choice says, and waits; at a free place it
/// stands there. A name typed first joins it.
#[test]
fn one_end_of_a_wire_or_at_a_free_place_is_one_click() {
    let mut h = H::new(SEED + 1);
    h.points_at(&[(0.0, 0.0)]);
    line(&mut h, json!([[0, 0], [60, 0]]));
    let _ = h.s.zoom_extents();
    h.s.start("addreference").unwrap();
    assert_eq!(prompt(&h), "Click a wire, a cable or a free place, or type a cable or a name or [TwoEnds/From/List]:");
    let shown = h.s.preview(ecad_canvas::geom::Vec2::new(40.0, 0.0));
    assert!(!shown.is_empty(), "the arrow is shown before the click");
    let head = h.head();
    click(&mut h, 40.0, 0.0);
    assert_eq!(h.head(), head + 1, "nothing more is asked");
    let made = arrows(&mut h);
    let [(a, name, direction)] = made.as_slice() else { panic!("{made:?}") };
    assert_eq!((name.as_str(), *direction), ("", Some(To)));
    let (tail, wired) = point(&mut h, *a, "1");
    assert!(wired && tail.dist(Pt::new(60.0, 0.0)) < 1e-6, "its tail is on the wire's end: {tail:?}");
    assert!(point(&mut h, *a, "2").0.x > 60.0, "it points away from the wire");

    // The next two are joined by the name typed first, at free places; the second arrives.
    h.s.cmdline("24V").unwrap();
    click(&mut h, 30.0, 40.0);
    h.s.cmdline("From").unwrap();
    assert!(prompt(&h).ends_with("[TwoEnds/To/List]:"), "{}", prompt(&h));
    h.s.cmdline("24V").unwrap();
    click(&mut h, 90.0, 40.0);
    // And one at a free place, by its click alone.
    let before = arrows(&mut h).len();
    click(&mut h, 60.0, 80.0);
    assert_eq!(arrows(&mut h).len(), before + 1);
    let free = arrows(&mut h).into_iter().find(|(x, n, _)| n.is_empty() && x != a).unwrap();
    assert_eq!(free.2, Some(From));
    assert!(point(&mut h, free.0, "2").0.dist(Pt::new(60.0, 80.0)) < 1e-6, "its tip is where the click was");
    assert!(ecad_electrical::continuations::waits(&h.doc(), free.0));
    assert_eq!(arrows(&mut h).iter().filter(|(_, n, d)| n == "24V" && *d == Some(From)).count(), 1);
    h.s.input(Input::Enter).unwrap();
    assert!(h.s.running.is_none(), "Enter ends");
    assert_eq!(h.doc().continuation_names().count(), 2);
}

/// One end of a cable is one click on it: past the loose ends of its wires, on the side of the click, and it waits.
#[test]
fn one_end_of_a_cable_is_one_click() {
    let (mut h, [first, _], k) = cable();
    h.activate(first);
    let _ = h.s.zoom_extents();
    let ends: Vec<Pt> = {
        let doc = h.doc();
        let routes = doc.routes_on(first).filter(|r| doc.cables_on_route(*r).contains(&k)).collect::<Vec<_>>();
        routes
            .iter()
            .flat_map(|r| doc.routes()[r].end_points().unwrap().into_iter().zip(doc.routes()[r].ends))
            .filter(|(_, e)| *e == RouteEnd::Free)
            .map(|(p, _)| p)
            .collect()
    };
    let right = ends.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    h.s.start("addreference").unwrap();
    let head = h.head();
    click(&mut h, right - 5.0, ends.iter().find(|p| p.x == right).unwrap().y);
    assert_eq!(h.head(), head + 1, "nothing more is asked");
    let made = cable_references(&h.doc());
    let [end] = made.as_slice() else { panic!("{made:?}") };
    assert!(end.direction == To && end.orphan, "{end:?}");
    let at = ecad_electrical::references::cables::markers_on_page(&h.doc(), first, &ecad_engine::styles::draw::LOOK)[0].at;
    assert!(at.x > right, "past the loose ends: {at:?}");
}

/// What was selected waits for Enter, so that the way it goes can be changed first; then each wire gets its end.
#[test]
fn one_end_on_each_selected_wire_at_enter() {
    let mut h = H::new(SEED + 9);
    let page = h.first_page();
    h.points_at(&[(0.0, 0.0), (0.0, 10.0)]);
    let lines = [line(&mut h, json!([[0, 0], [60, 0]])), line(&mut h, json!([[0, 10], [60, 10]]))];
    let handles = lines.map(|r| h.line_handle(page, r));
    h.s.set_selection(handles.to_vec());
    h.s.start("addreference").unwrap();
    assert!(prompt(&h).starts_with("Press Enter to put it on what is selected"), "{}", prompt(&h));
    assert!(arrows(&mut h).is_empty());
    h.s.cmdline("From").unwrap();
    h.s.input(Input::Enter).unwrap();
    assert_eq!(arrows(&mut h).iter().map(|(_, _, d)| *d).collect::<Vec<_>>(), [Some(From), Some(From)]);
    assert!(prompt(&h).starts_with("Click a wire"), "{}", prompt(&h));
}

/// Several selected wires are taken one after the other.
#[test]
fn several_selected_wires_are_taken_in_turn() {
    let mut h = H::new(SEED + 2);
    let page = h.first_page();
    h.points_at(&[(0.0, 0.0), (0.0, 10.0)]);
    let lines = [line(&mut h, json!([[0, 0], [60, 0]])), line(&mut h, json!([[0, 10], [60, 10]]))];
    let handles = lines.map(|r| h.line_handle(page, r));
    h.s.set_selection(handles.to_vec());
    h.s.start("addreference").unwrap();
    h.s.cmdline("TwoEnds").unwrap();
    h.s.input(Input::Enter).unwrap();
    // The first one's end, joined with a free place; the next is taken by itself.
    for y in [40.0, 80.0] {
        assert!(prompt(&h).starts_with("Click the other end"), "{}", prompt(&h));
        click(&mut h, 90.0, y);
    }
    assert_eq!(arrows(&mut h).len(), 4);
    let doc = h.doc();
    let joined = lines.iter().filter(|r| doc.routes()[r].ends.iter().all(|e| *e != RouteEnd::Free)).count();
    assert_eq!(joined, 2, "each line ends in its own arrow");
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
