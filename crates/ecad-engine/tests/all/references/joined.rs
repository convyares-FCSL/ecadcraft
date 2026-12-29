//! Two reference ends joined: clicked one after the other on any page, or one placed now and found later. One step to
//! undo, one net, and the texts at their fixed places.

use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::continuations::{self, TextPlaceOf};
use ecad_electrical::references::waiting;
use ecad_model::{AidId, PageId, Pt, RepresentationId, RouteId, Subject};
use serde_json::json;

use crate::common::{H, id};

fn click(h: &mut H, x: f64, y: f64) {
    let at = Vec2::new(x, y);
    h.s.cursor = at;
    let _ = h.s.input(Input::Point(at));
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn line(h: &mut H, y: f64) -> RouteId {
    id(&h.run("wire", json!({"points": [[0, y], [60, y]]})).unwrap(), "route")
}

/// A line that ends in the open on each of two pages, both from a terminal at its left; the first page is shown.
fn two_pages(seed: u64) -> (H, [PageId; 2], [RouteId; 2]) {
    let mut h = H::new(seed);
    let first = h.first_page();
    h.points_at(&[(0.0, 0.0)]);
    let a = line(&mut h, 0.0);
    let second: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(second);
    h.points_at(&[(0.0, 0.0)]);
    let b = line(&mut h, 0.0);
    h.activate(first);
    let _ = h.s.zoom_extents();
    (h, [first, second], [a, b])
}

fn arrows(h: &mut H) -> Vec<(AidId, RepresentationId)> {
    let doc = h.doc();
    doc.aids().keys().filter_map(|a| Some((*a, doc.representations_of(Subject::Aid(*a)).next()?.0))).collect()
}

/// Both lines are one net.
fn one_net(h: &mut H, lines: [RouteId; 2]) -> bool {
    let doc = h.doc();
    let of = |r: RouteId| {
        let end = doc.routes()[&r].ends.iter().find_map(|e| e.point()).unwrap();
        doc.connectivity().net_of_connection_point(end)
    };
    of(lines[0]).is_some() && of(lines[0]) == of(lines[1])
}

/// Changes what the tool makes next, as its card does.
fn next<R>(h: &mut H, f: impl FnOnce(&mut ecad_engine::references::next::Choice) -> R) -> R {
    h.project.clone().configure(&mut h.s, |p| f(&mut p.defaults.reference)).unwrap()
}

/// Shows the page as the window does while the tool runs: its first end is kept, and the tool goes on there.
fn show(h: &mut H, page: PageId) {
    assert!(next(h, ecad_engine::references::next::Choice::keep_first), "there is a first end to keep");
    h.activate(page);
    let _ = h.s.zoom_extents();
    h.s.start("addreference").unwrap();
}

#[test]
fn two_ends_clicked_on_two_pages_are_joined_in_one_step() {
    let (mut h, pages, lines) = two_pages(35_100);
    h.s.start("addreference").unwrap();
    h.s.cmdline("TwoEnds").unwrap();
    let head = h.head();
    next(&mut h, |c| c.description = "TO FIELD".into());
    click(&mut h, 40.0, 0.0);
    assert_eq!(h.head(), head, "nothing is made before the other end is known");
    assert!(prompt(&h).starts_with("Click the other end, on any page"), "{}", prompt(&h));
    show(&mut h, pages[1]);
    next(&mut h, |c| c.description = "FROM PANEL".into());
    click(&mut h, 40.0, 0.0);
    assert_eq!(h.head(), head + 1, "one step");
    assert!(one_net(&mut h, lines));
    let doc = h.doc();
    let made = arrows(&mut h);
    let [(a, ra), (b, rb)] = made.as_slice() else { panic!("{made:?}") };
    assert_eq!((doc.linked_arrow(*a), doc.linked_arrow(*b)), (Some(*b), Some(*a)));
    let of = |r: &RepresentationId| (doc.representations()[r].page, continuations::description_of(&doc, *r).unwrap().to_string());
    let mut said = [of(ra), of(rb)];
    said.sort_by_key(|(p, _)| *p != pages[0]);
    assert_eq!(said, [(pages[0], "TO FIELD".to_string()), (pages[1], "FROM PANEL".to_string())]);
    h.s.cancel();
    h.cmdline("u");
    assert!(arrows(&mut h).is_empty() && !one_net(&mut h, lines), "one undo takes both");
    h.cmdline("redo");
    assert!(one_net(&mut h, lines), "and redo joins them again");
}

#[test]
fn an_end_placed_alone_is_found_by_its_description_or_page_and_joined() {
    let (mut h, pages, lines) = two_pages(35_101);
    h.run("addreference", json!({"direction": "to", "at": [60, 0], "description": "TO PSU"})).unwrap();
    let ends = waiting::all(&h.doc());
    let [w] = ends.as_slice() else { panic!("{ends:?}") };
    assert_eq!((w.description.as_str(), w.page), ("TO PSU", pages[0]));
    for typed in ["psu", w.place.as_str(), "page", ""] {
        assert!(w.matches(typed), "{typed}");
    }
    assert!(!w.matches("pump"));

    h.activate(pages[1]);
    let _ = h.s.zoom_extents();
    h.s.start("addreference").unwrap();
    h.s.cmdline("TwoEnds").unwrap();
    click(&mut h, 40.0, 0.0);
    h.s.cmdline("nothing like it").unwrap();
    assert!(h.s.running.is_some() && arrows(&mut h).len() == 1, "a word that finds none is said, and nothing is guessed");
    let head = h.head();
    h.s.cmdline("psu").unwrap();
    assert_eq!(h.head(), head + 1);
    assert!(one_net(&mut h, lines));
    assert!(waiting::all(&h.doc()).is_empty());
}

/// The other end erased, the one left waits again; Undo joins them.
#[test]
fn an_erased_end_leaves_the_other_waiting() {
    let (mut h, pages, lines) = two_pages(35_102);
    let v = h.run("addreference", json!({"direction": "to", "at": [60, 0], "other": {"page": pages[1].hex(), "at": [60, 0]}})).unwrap();
    assert!(one_net(&mut h, lines), "{v}");
    let rep: RepresentationId = id(&v, "reference");
    let item = h.doc().representations()[&rep].items[0];
    let handle = h.handle_of(pages[0], item);
    h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    assert!(!one_net(&mut h, lines));
    assert_eq!(waiting::all(&h.doc()).len(), 1);
    h.cmdline("u");
    assert!(one_net(&mut h, lines));
}

/// Two potentials: the person is told first, and may join them all the same.
#[test]
fn ends_of_two_potentials_are_joined_after_it_is_said() {
    let mut h = H::new(35_103);
    h.points_at(&[(0.0, 0.0), (0.0, 20.0)]);
    for (y, name) in [(0, "24V"), (20, "0V")] {
        h.run("wire", json!({"points": [[0, y], [60, y]], "potential": name})).unwrap();
    }
    let _ = h.s.zoom_extents();
    h.s.start("addreference").unwrap();
    h.s.cmdline("TwoEnds").unwrap();
    click(&mut h, 40.0, 0.0);
    click(&mut h, 40.0, 20.0);
    assert!(prompt(&h).contains("24V") && prompt(&h).contains("0V") && prompt(&h).contains("Join them?"), "{}", prompt(&h));
    assert!(arrows(&mut h).is_empty());
    h.s.cmdline("No").unwrap();
    assert!(prompt(&h).starts_with("Click the other end"), "{}", prompt(&h));
    click(&mut h, 40.0, 20.0);
    h.s.cmdline("Yes").unwrap();
    assert_eq!(arrows(&mut h).len(), 2);
}

/// An end that has its other one refuses a third; linked with none, both wait.
#[test]
fn a_joined_end_is_not_joined_twice_and_can_be_parted() {
    let (mut h, pages, lines) = two_pages(35_104);
    let v = h.run("addreference", json!({"direction": "to", "at": [60, 0], "other": {"page": pages[1].hex(), "at": [60, 0]}})).unwrap();
    let e = h.run("addreference", json!({"direction": "from", "at": [90, 90], "link": v["reference"]})).unwrap_err();
    assert!(e.to_string().contains("joined already"), "{e}");
    h.run("setprop", json!({"aids": [v["arrow"]], "key": "link", "value": null})).unwrap();
    assert!(!one_net(&mut h, lines));
    let ends = waiting::all(&h.doc());
    assert_eq!(ends.len(), 2);
    h.run("setprop", json!({"aids": [v["arrow"]], "key": "link", "value": v["partner"]})).unwrap();
    assert!(one_net(&mut h, lines));
}

/// Number behind the arrow above the line, place behind it below, description in front: on every arrow, whatever is near.
#[test]
fn the_three_texts_stand_at_their_places_every_way_the_arrow_points() {
    let mut h = H::new(35_105);
    let page = h.first_page();
    let mut reps: Vec<RepresentationId> = Vec::new();
    for (i, turn) in [0, 90, 180, 270].into_iter().enumerate() {
        let v = h.run("addreference", json!({"direction": "to", "at": [i * 60, 0], "rotation": turn})).unwrap();
        reps.push(id(&v, "reference"));
    }
    let doc = h.doc();
    assert_eq!(doc.representations_on(page).filter(|(_, r)| matches!(r.subject, Subject::Aid(_))).count(), 4);
    for rep in reps {
        let a = continuations::arrow(&doc, rep).unwrap();
        let d = Pt::new(a.tip.x - a.foot.x, a.tip.y - a.foot.y);
        let along = |p: Pt| ((p.x - a.foot.x) * d.x + (p.y - a.foot.y) * d.y) / (d.x * d.x + d.y * d.y);
        let at = |of| continuations::text_set(&a, of, 1.0).at;
        let (number, place, words) = (at(TextPlaceOf::Number), at(TextPlaceOf::Place), at(TextPlaceOf::Description));
        assert!(along(number).abs() < 1e-6 && along(place).abs() < 1e-6, "behind, where the wire meets it: {a:?}");
        assert!(along(words) > 1.0, "in front: {a:?}");
        // Above as the text reads: up the page, or to the left of an upright line.
        let above = if d.y.abs() > d.x.abs() { number.x < place.x } else { number.y > place.y };
        assert!(above, "{a:?}");
    }
}

/// Numbered, the wire shows its number behind both arrows, on the page shown and on the other.
#[test]
fn the_number_behind_the_arrow_follows_the_wire() {
    let (mut h, pages, lines) = two_pages(35_106);
    h.run("addreference", json!({"direction": "to", "at": [60, 0], "other": {"page": pages[1].hex(), "at": [60, 0]}})).unwrap();
    let wire = ecad_electrical::wires::routes::wire_of_route(&h.doc(), lines[0]).expect("one wire over both pages");
    let n = h.p(|p| p.change_count());
    h.run("wirenumber", json!({"wire": wire.hex(), "value": "77"})).unwrap();
    let changed = h.p(|p| p.changes_since(n)).expect("the pages are known");
    assert!(pages.iter().all(|p| changed.contains(p)), "both pages are drawn again: {changed:?}");
    let doc = h.doc();
    for (_, rep) in arrows(&mut h) {
        let page = doc.representations()[&rep].page;
        let texts = ecad_electrical::devices::texts::all_texts_measured(&doc, page, None, &ecad_engine::styles::draw::LOOK);
        assert!(texts.iter().any(|t| t.text.rep == rep && t.text.value == "77"), "{texts:?}");
    }
}

/// A cable's end shows its description past its flag's point, clear of the flag; set in Properties and with the end.
#[test]
fn a_cables_end_shows_its_description_in_front_of_its_flag() {
    use ecad_electrical::cables::layout::Role;
    let mut h = H::new(35_107);
    let page = h.first_page();
    for y in [0, 5] {
        h.run("wire", json!({"points": [[0, y], [60, y]]})).unwrap();
    }
    let k: ecad_model::CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 12], "tag": "C1"})).unwrap(), "cable");
    let v = h.run("addreference", json!({"cable": k.hex(), "direction": "to", "at": [65, 3], "description": "TO PSU"})).unwrap();
    let rep: RepresentationId = id(&v, "reference");
    let words = |h: &mut H| {
        let doc = h.doc();
        let drawn = ecad_electrical::cables::layout::cables_on_page(
            &doc,
            &ecad_electrical::wires::routes::LineWires::new(&doc),
            page,
            &Default::default(),
            1e-6,
            &|t| t.len() as f64,
            &ecad_engine::styles::draw::LOOK,
        );
        let part = drawn.into_values().flat_map(|d| d.parts).find(|p| p.role == Role::ReferenceDescription && p.reference == Some(rep));
        part.map(|p| match p.shape {
            ecad_electrical::cables::layout::Shape::Text { at, value, .. } => (at, value),
            other => panic!("{other:?}"),
        })
    };
    let (at, value) = words(&mut h).expect("the description");
    assert_eq!(value, "TO PSU");
    let flags = ecad_electrical::cables::layout::flag_boxes(&h.doc(), page, &[k].into(), &ecad_engine::styles::draw::LOOK);
    assert!(at.x > flags[0].1.1.x, "{at:?} past {flags:?}");
    h.run("setprop", json!({"reference": rep.hex(), "key": "description", "value": null})).unwrap();
    assert!(words(&mut h).is_none());
}
