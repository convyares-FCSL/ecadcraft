//! A drawn contact's description (docs/user/references.md, "Contact descriptions"): stored on that symbol, set
//! and cleared with `contactdescription`, refused when too long or on anything but a device's symbol.

use crate::common::{H, id};
use ecad_model::{DeviceId, RepresentationId};
use serde_json::json;

fn description(h: &mut H, r: RepresentationId) -> Option<String> {
    h.doc().representations().get(&r).and_then(|x| x.description.as_ref().map(ToString::to_string))
}

#[test]
fn a_contact_keeps_its_own_description_and_null_clears_it() {
    let mut h = H::new(7301);
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap(), "device");
    let no: RepresentationId = id(&h.run("place", json!({"symbol": "no", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    let nc: RepresentationId = id(&h.run("place", json!({"symbol": "nc", "at": [240, 200], "device": k.hex()})).unwrap(), "representation");
    let r = h.run("contactdescription", json!({"representation": no.hex(), "text": "  Stops the pump "})).unwrap();
    assert_eq!(r["description"], "Stops the pump");
    assert_eq!((description(&mut h, no).as_deref(), description(&mut h, nc)), (Some("Stops the pump"), None), "only that contact");
    // Moving the contact keeps it.
    let page = h.doc().representations()[&no].page;
    let item = h.doc().representations()[&no].items[0];
    let handle = h.handle_of(page, item);
    h.run("move", json!({"handles": [handle.hex()], "delta": [20, 0]})).unwrap();
    assert_eq!(description(&mut h, no).as_deref(), Some("Stops the pump"));
    h.run("contactdescription", json!({"representation": no.hex(), "text": null})).unwrap();
    assert_eq!(description(&mut h, no), None);
}

#[test]
fn a_description_too_long_or_off_a_device_symbol_is_refused() {
    let mut h = H::new(7302);
    let k = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let coil: RepresentationId = id(&k, "representation");
    let head = h.head();
    let e = h.run("contactdescription", json!({"representation": coil.hex(), "text": "x".repeat(41)})).unwrap_err();
    assert!(e.contains("at most 40 characters"), "{e}");
    let e = h.run("contactdescription", json!({"representation": coil.hex(), "text": "two\nlines"})).unwrap_err();
    assert!(e.contains("one line"), "{e}");
    // A wire's drawn route is no device symbol.
    let w = h.wire_pp(&[(0.0, 0.0), (40.0, 0.0)]).unwrap();
    let route = h.doc().representations().iter().find(|(_, r)| matches!(r.subject, ecad_model::Subject::Route(_))).map(|(i, _)| *i).unwrap();
    let _ = w;
    let head2 = h.head();
    assert!(h.run("contactdescription", json!({"representation": route.hex(), "text": "no"})).is_err());
    assert_eq!(h.head(), head2, "a refusal writes nothing");
    assert_ne!(head, head2);
}

/// The texts on `page` drawn for symbol `of` (a coil: its table): (value, at).
fn table_texts(h: &mut H, page: ecad_model::PageId, of: RepresentationId) -> Vec<(String, ecad_model::Pt)> {
    h.p(|p| {
        ecad_engine::references::draw::devices::parts_on_page(p.ledger.document(), page)
            .into_iter()
            .filter(|part| part.rep == of)
            .filter_map(|part| match part.shape {
                ecad_electrical::references::devices::table::Shape::Text { value, at, .. } => Some((value, at)),
                ecad_electrical::references::devices::table::Shape::Line(..) => None,
            })
            .collect()
    })
}

#[test]
fn the_table_prints_a_description_once_right_of_the_places_level_with_its_middle_pole() {
    let mut h = H::new(7303);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    let p3: RepresentationId = id(&h.run("place", json!({"symbol": "power3", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    h.run("place", json!({"symbol": "no", "at": [300, 200], "device": k.hex()})).unwrap();
    h.run("contactdescription", json!({"representation": p3.hex(), "text": "Kills supply 1"})).unwrap();
    let page = h.doc().representations()[&p3].page;
    let texts = table_texts(&mut h, page, head);
    let mine: Vec<_> = texts.iter().filter(|(v, _)| v == "Kills supply 1").collect();
    assert_eq!(mine.len(), 1, "once for the three poles: {texts:?}");
    let at = mine[0].1;
    // The three poles' far labels 2, 4 and 6: the text is level with 4 and right of every place.
    let label = |v: &str| texts.iter().find(|(x, _)| x == v).map(|(_, p)| *p).unwrap();
    assert!((at.y - label("4").y).abs() < 1e-6, "level with the middle pole");
    assert!(texts.iter().filter(|(v, _)| v.contains('/')).all(|(_, p)| p.x < at.x), "right of the places: {texts:?}");
    // The contacts reply says it too, for agents.
    let r = h.run("contacts", json!({"device": k.hex()})).unwrap();
    assert!(r["rows"].as_array().unwrap().iter().any(|row| row["description"] == "Kills supply 1"), "{r}");
}

#[test]
fn a_change_over_contact_is_one_row_with_its_three_labels_and_one_description() {
    let mut h = H::new(7304);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    h.run("setprop", json!({"device": k.hex(), "key": "contacts", "value": "1CO+1NO"})).unwrap();
    let co: RepresentationId = id(&h.run("place", json!({"symbol": "co", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    h.run("contactdescription", json!({"representation": co.hex(), "text": "Pump run or stop"})).unwrap();
    let r = h.run("contacts", json!({"device": k.hex()})).unwrap();
    let rows = r["rows"].as_array().unwrap();
    let mine: Vec<_> = rows.iter().filter(|x| x["representation"] == co.hex()).collect();
    assert_eq!(mine.len(), 1, "one row for the change-over: {r}");
    assert_eq!((mine[0]["labels"].as_str(), mine[0]["kind"].as_str()), (Some("11/12/14"), Some("CO")), "{r}");
    assert_eq!(mine[0]["state"], "drawn", "it takes the offered CO: {r}");
    let page = h.doc().representations()[&co].page;
    assert_eq!(table_texts(&mut h, page, head).iter().filter(|(v, _)| v == "Pump run or stop").count(), 1);
}

#[test]
fn a_table_or_the_project_can_hide_the_descriptions() {
    let mut h = H::new(7305);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    let no: RepresentationId = id(&h.run("place", json!({"symbol": "no", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    h.run("contactdescription", json!({"representation": no.hex(), "text": "Stops the pump"})).unwrap();
    let page = h.doc().representations()[&no].page;
    let shown = |h: &mut H| table_texts(h, page, head).iter().any(|(v, _)| v == "Stops the pump");
    assert!(shown(&mut h));
    h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": "hidden"})).unwrap();
    assert!(!shown(&mut h), "this table hides them");
    h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": null})).unwrap();
    h.run("setdefault", json!({"key": "print.contact_table_descriptions", "level": "project", "value": "hidden"})).unwrap();
    assert!(!shown(&mut h), "the project hides them");
    h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": "shown"})).unwrap();
    assert!(shown(&mut h), "the table's own choice wins");
    assert!(h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": "maybe"})).is_err());
}

#[test]
fn a_projects_own_row_symbol_changes_every_table() {
    let mut h = H::new(7306);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    let no: RepresentationId = id(&h.run("place", json!({"symbol": "no", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    let page = h.doc().representations()[&no].page;
    let place_x = |h: &mut H| table_texts(h, page, head).iter().find(|(v, _)| v.contains('/')).map(|(_, p)| p.x).unwrap();
    let before = place_x(&mut h);
    // A company's own NO row: the place further right, its labels where it says.
    h.run(
        "symbolnew",
        json!({
            "name": "Our NO row", "key": "contact_no",
            "graphics": [{"kind": "line", "a": [-4, 0], "b": [4, 0]}],
            "slots": [
                {"text": "contact_label.1", "at": [-5, 0]},
                {"text": "contact_label.2", "at": [5, 0]},
                {"text": "contact_place", "at": [20, 0]},
            ],
        }),
    )
    .unwrap();
    assert!(place_x(&mut h) > before, "the table follows the project's own row symbol");
}

#[test]
fn the_table_is_one_group_and_dragging_it_keeps_its_new_place() {
    let mut h = H::new(7307);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    h.run("place", json!({"symbol": "no", "at": [200, 200], "device": k.hex()})).unwrap();
    let page = h.doc().representations()[&head].page;
    let parts: Vec<String> = h.p(|p| (0u32..400).map_while(|i| p.pages[&page].map.reference(head, i)).map(|x| x.hex()).collect());
    assert!(parts.len() > 3, "a bar and a row: {parts:?}");
    // One selectable group holds every part.
    let grouped = h.p(|p| {
        p.pages[&page]
            .last
            .as_ref()
            .expect("drawn")
            .groups
            .iter()
            .any(|g| g.selectable && parts.iter().all(|x| g.members.iter().any(|m| m.hex() == *x)))
    });
    assert!(grouped, "the table's parts are one group");
    let label = |h: &mut H| table_texts(h, page, head).iter().find(|(v, _)| v == "13").map(|(_, p)| *p).unwrap();
    let before = label(&mut h);
    h.run("move", json!({"handles": parts, "delta": [30, -10]})).unwrap();
    let after = label(&mut h);
    assert!((after.x - before.x - 30.0).abs() < 1e-6 && (after.y - before.y + 10.0).abs() < 1e-6, "{before:?} → {after:?}");
    let r = h.run("contacts", json!({"device": k.hex()})).unwrap();
    assert!(r["placement"].as_str().is_some_and(|p| p.starts_with("at ")), "the place is stored: {r}");
}
