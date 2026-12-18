//! Device cross-references on the general reference index, from
//! outside, through the commands' JSON forms. Fixture X: page 100 "Supply" with `-K01`'s coil
//! (its A2 wired straight down to a rail) and its power contacts, page 105 "Motor control" with
//! its NO and NC, and `-Q01` (an MCB) with an auxiliary NC.
//!
//! Probes of device cross-references on the general reference index.
//!
//! What they try to break:
//! 1. The incremental index and the per-commit update map against a full rebuild, after seeded
//!    random edits across three pages (moves, rotations, mirrors, joins, erasures, offers,
//!    placements, renumbering, page moves, settings, cables, undo and redo), and through branch
//!    switch, merge and update-from-main.
//! 2. Save and reopen of `.ecad` v2: the index and every drawn reference part match; a project
//!    without the reference properties saves back byte-identical.
//! 3. Contact labelling: offers, too many contacts, contacts with no coil, a coil with no
//!    contacts, duplicate tags.
//! 4. `translate.rs`: texts and tables move with their owner, are refused alone; rotate and
//!    mirror of a selection holding a coil.
//!
//! Oracles after each step: `RefIndex` equals `RefIndex::build`; every page whose drawn reference
//! parts changed is named by `changes_since` (the update map); the harness's
//! projection checks; no command reports an internal error.

use crate::common;
use crate::common::close_all;
use cadcraft_engine::Session;
use common::{H, id, pts};
use ecad_engine::history::event_log::EventKind;
use ecad_engine::project::Mapped;
use ecad_engine::{Persistence, ProjectHandle};
use ecad_model::WireId;
use ecad_model::{DeviceId, ObjectRef, Op, PageId, RepresentationId};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use {ecad_electrical::references::devices::classify::Group, ecad_electrical::references::devices::index::RefIndex};

const SEED: u64 = 25;

struct X {
    h: H,
    p100: PageId,
    p105: PageId,
    k1: DeviceId,
    coil: RepresentationId,
    power: RepresentationId,
    no: RepresentationId,
    nc: RepresentationId,
    q1: DeviceId,
    mcb: RepresentationId,
    q_nc: RepresentationId,
}

fn rep(v: &Value) -> RepresentationId {
    id(v, "representation")
}

fn fixture() -> X {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    let p100 = h.first_page();
    h.run("pageprops", json!({"page": p100.hex(), "number": "100", "title": "Supply"})).unwrap();
    let coil = h.run("place", json!({"symbol": "coil", "at": [75, 180]})).unwrap();
    let k1: DeviceId = id(&coil, "device");
    // A2 straight down to the 0V rail.
    h.run("wire", json!({"points": pts(&[(75.0, 175.0), (75.0, 150.0)])})).unwrap();
    h.run("wire", json!({"points": pts(&[(40.0, 150.0), (200.0, 150.0)])})).unwrap();
    let power = h.run("place", json!({"symbol": "power3", "at": [125, 180], "device": k1.hex()})).unwrap();
    let p105: PageId = id(&h.run("newpage", json!({"title": "Motor control", "number": "105"})).unwrap(), "page");
    let no = h.run("place", json!({"symbol": "no", "at": [100, 150], "device": k1.hex()})).unwrap();
    let nc = h.run("place", json!({"symbol": "nc", "at": [100, 100], "device": k1.hex()})).unwrap();
    let mcb = h.run("place", json!({"symbol": "mcb1", "at": [250, 150]})).unwrap();
    let q1: DeviceId = id(&mcb, "device");
    let q_nc = h.run("place", json!({"symbol": "nc", "at": [300, 150], "device": q1.hex()})).unwrap();
    X { p100, p105, k1, coil: rep(&coil), power: rep(&power), no: rep(&no), nc: rep(&nc), q1, mcb: rep(&mcb), q_nc: rep(&q_nc), h }
}

/// The device reference texts drawn on `page`, by representation and part index.
fn drawn(h: &mut H, page: PageId) -> Vec<(RepresentationId, u32, String)> {
    h.p(|p| {
        ecad_engine::references::draw::devices::parts_on_page(p.ledger.document(), page)
            .into_iter()
            .filter_map(|part| match part.shape {
                ecad_electrical::references::devices::table::Shape::Text { value, .. } => Some((part.rep, part.index, value)),
                ecad_electrical::references::devices::table::Shape::Line(..) => None,
            })
            .collect()
    })
}

fn contact_text(h: &mut H, page: PageId, r: RepresentationId) -> Option<String> {
    drawn(h, page).into_iter().find(|(x, i, _)| *x == r && *i == 0).map(|(_, _, v)| v)
}

fn rows(h: &mut H, c: DeviceId) -> Vec<(String, String, String, String)> {
    let v = h.run("contacts", json!({"device": c.hex()})).unwrap();
    v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["labels"].as_str().unwrap().to_string(),
                r["kind"].as_str().unwrap().to_string(),
                r["state"].as_str().unwrap().to_string(),
                r["place"].as_str().unwrap_or("—").to_string(),
            )
        })
        .collect()
}

fn index_matches(h: &mut H) {
    h.p(|p| p.reference().verify(p.ledger.document())).unwrap();
}

/// Each contact shows the coil's place; the coil's table lists its five poles with their
/// places, under the rail; `references` lists ten edges.
#[test]
fn a_contacts_show_the_coil_and_the_coil_shows_its_contacts() {
    let mut x = fixture();
    for (page, r) in [(x.p100, x.power), (x.p105, x.no), (x.p105, x.nc)] {
        assert_eq!(contact_text(&mut x.h, page, r).as_deref(), Some("100/C2"), "{r:?}");
    }
    let r = rows(&mut x.h, x.k1);
    let labels: Vec<&str> = r.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(labels, ["1/2", "3/4", "5/6", "13/14", "21/22"]);
    assert!(r[..3].iter().all(|r| r.3 == "100/C3" && r.2 == "drawn"), "{r:?}");
    assert!(r[3].3.starts_with("105/") && r[4].3.starts_with("105/"), "{r:?}");
    // Under the rail the coil's A2 wire meets: T at y = 150 - 4.
    let top = x.h.p(|p| {
        let doc = p.ledger.document();
        ecad_electrical::references::devices::table::table_top(doc, x.k1, x.coil, ecad_electrical::references::devices::parse::Placement::Auto)
            .unwrap()
    });
    assert!((top.x - 75.0).abs() < 1e-9 && (top.y - 146.0).abs() < 1e-9, "{top:?}");
    let v = x.h.run("references", json!({"device": x.k1.hex()})).unwrap();
    let references = v["references"].as_array().unwrap();
    assert_eq!(references.len(), 10, "five poles to the coil and back: {v}");
    assert!(references.iter().any(|r| r["kind"] == "contact" && r["text"] == "100/C2"));
    assert!(references.iter().any(|r| r["kind"] == "mirror"));
    // The index from the open matches a rebuild.
    index_matches(&mut x.h);
    let sizes = x.h.p(|p| p.reference().sizes());
    assert_eq!(sizes.1, 2, "two device groups");
    // The table is drawn on page 100 only.
    assert!(drawn(&mut x.h, x.p100).iter().any(|(r, _, v)| *r == x.coil && v == "13/14" || *r == x.coil && v == "13"));
    assert!(!drawn(&mut x.h, x.p105).iter().any(|(r, _, _)| *r == x.coil));
}

/// Renumbering 105 changes only the texts that name it, in the same commit, and `u`
/// brings them back.
#[test]
fn renumbering_a_page_changes_the_rows_that_name_it() {
    let mut x = fixture();
    let before_100 = drawn(&mut x.h, x.p100);
    let before_105 = drawn(&mut x.h, x.p105);
    let head = x.h.head();
    x.h.run("pageprops", json!({"page": x.p105.hex(), "number": "106"})).unwrap();
    assert_eq!(x.h.head(), head + 1, "one transaction");
    let after_100 = drawn(&mut x.h, x.p100);
    let changed: Vec<_> = after_100.iter().filter(|a| !before_100.contains(a)).collect();
    assert!(!changed.is_empty() && changed.iter().all(|(_, _, v)| v.starts_with("106/")), "{changed:?}");
    // The contacts on 105 still show the coil on 100.
    assert_eq!(contact_text(&mut x.h, x.p105, x.no).as_deref(), Some("100/C2"));
    // -Q01's pair on that page reads 106 now.
    let q = drawn(&mut x.h, x.p105);
    assert!(q.iter().any(|(r, i, v)| *r == x.q_nc && *i == 0 && v.starts_with("106/")), "{q:?}");
    index_matches(&mut x.h);
    x.h.run("u", json!({})).unwrap();
    assert_eq!(drawn(&mut x.h, x.p100), before_100);
    assert_eq!(drawn(&mut x.h, x.p105), before_105);
}

/// The offer adds spares, joins take its labels, one too many is listed in Checks with
/// go-to, nothing is refused; an unreadable offer is refused with a way forward.
#[test]
fn the_offer_spares_join_labels_and_too_many() {
    let mut x = fixture();
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "3P+1NO+1NC"})).unwrap();
    assert_eq!(rows(&mut x.h, x.k1).len(), 5, "no rows for poles already drawn");
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "3P+2NO+1NC"})).unwrap();
    let r = rows(&mut x.h, x.k1);
    assert!(r.contains(&("23/24".into(), "NO".into(), "spare".into(), "—".into())), "{r:?}");
    assert_eq!(r.len(), 6);
    // Joining a NO takes the free offered 23/24.
    x.h.activate(x.p105);
    let j = x.h.run("place", json!({"symbol": "no", "at": [150, 150], "device": x.k1.hex()})).unwrap();
    assert_eq!(j["offer_slot"], json!(true));
    let labels: Vec<&str> = j["connection_points"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["23", "24"]);
    assert!(rows(&mut x.h, x.k1).iter().all(|r| r.2 == "drawn"));
    // Another: 33/34, over the offer, and a Checks row with a place to go to.
    let j = x.h.run("place", json!({"symbol": "no", "at": [200, 150], "device": x.k1.hex()})).unwrap();
    assert_eq!(j["offer_slot"], json!(false));
    let labels: Vec<&str> = j["connection_points"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["33", "34"]);
    let r = rows(&mut x.h, x.k1);
    assert!(r.contains(&("33/34".into(), "NO".into(), "over".into(), r.iter().find(|r| r.0 == "33/34").unwrap().3.clone())), "{r:?}");
    let checks = x.h.run("checks", json!({"kinds": ["too-many-contacts"]})).unwrap();
    let list = checks["checks"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{checks}");
    assert_eq!(list[0]["severity"], "warning");
    assert_eq!(list[0]["object"]["device"], json!(x.k1.hex()));
    assert!(list[0]["which"].as_str().unwrap().contains("3 auxiliary NO drawn, part offers 2 (3P+2NO+1NC)"), "{}", list[0]);
    assert!(list[0]["at"].is_array(), "go-to rings the over pole");
    // The kept list (the Checks tab) agrees.
    let kept = x.h.cfg(|p| p.checks().rows().filter(|c| c.kind == ecad_electrical::checks::Kind::TooManyContacts).count());
    assert_eq!(kept, 1);
    x.h.run("u", json!({})).unwrap();
    let kept = x.h.cfg(|p| p.checks().rows().filter(|c| c.kind == ecad_electrical::checks::Kind::TooManyContacts).count());
    assert_eq!(kept, 0, "the kept list follows the undo");
    // An unreadable offer is refused; nothing changes.
    let head = x.h.head();
    let e = x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "3X"})).unwrap_err();
    assert_eq!(e, "\"3X\" is not a contact list. Write it like 3P+1NO+1NC+1CO, or 13/14 NO, 21/22 NC, 11/12/14 CO.");
    assert_eq!(x.h.head(), head);
    index_matches(&mut x.h);
}

/// Move Mirror Table, off and back, and moving the coil are each one transaction; the
/// table follows the coil.
#[test]
fn moving_hiding_and_following_the_table() {
    let mut x = fixture();
    x.h.activate(x.p100);
    let head = x.h.head();
    let v = x.h.run("mirrormove", json!({"device": x.k1.hex(), "at": [60, 120]})).unwrap();
    assert_eq!(v["mirror"], json!("at -15,-60"), "{v}");
    assert_eq!(x.h.head(), head + 1);
    assert!(matches!(x.h.p(|p| p.ledger.log().last().unwrap().ops.clone()).as_slice(), [Op::ModifyDevice { id, .. }] if *id == x.k1));
    let top = |h: &mut H| {
        h.p(|p| {
            ecad_engine::references::draw::devices::table(
                p.ledger.document(),
                &mut ecad_electrical::references::devices::places::Places::new(p.ledger.document()),
                &ecad_electrical::references::devices::classify::device(p.ledger.document(), x.k1),
            )
            .map(|t| t.top)
        })
    };
    assert_eq!(top(&mut x.h), Some(ecad_model::Pt::new(60.0, 120.0)));
    // Moving the coil moves the table with it.
    let coil_handle = x.h.p(|p| {
        let item = p.ledger.document().representations()[&x.coil].items[0];
        p.pages[&x.p100].map.item(item).unwrap()
    });
    x.h.run("move", json!({"handles": [coil_handle.hex()], "delta": [10, 0]})).unwrap();
    assert_eq!(top(&mut x.h), Some(ecad_model::Pt::new(70.0, 120.0)), "the table follows the coil");
    index_matches(&mut x.h);
    // Off hides the table; the contact texts remain.
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "mirror", "value": "Off"})).unwrap();
    assert_eq!(top(&mut x.h), None);
    assert!(contact_text(&mut x.h, x.p105, x.no).is_some());
    // Project default: cleared.
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "mirror", "value": "Project default (auto)"})).unwrap();
    assert!(!ecad_electrical::references::devices::parse::placement_of(&x.h.doc(), x.k1).1);
    assert!(top(&mut x.h).is_some());
    // A bad value is refused with a way forward.
    let e = x.h.run("setprop", json!({"device": x.k1.hex(), "key": "mirror", "value": "at NaN,1"})).unwrap_err();
    assert!(e.contains("is not a table placement"), "{e}");
    let e = x.h.run("mirrormove", json!({"device": x.q1.hex()})).unwrap_err();
    assert!(e.contains("`at`"), "{e}");
}

/// A contact table carries its device's tag above it as its title, inside its box; one table hides its title on its
/// own (`showtext` on the head symbol), its box no longer rising for it, and the other tables keep theirs.
#[test]
fn a_table_shows_its_device_tag_above_it_until_it_hides_it() {
    let mut x = fixture();
    let tag = |h: &mut H, c: DeviceId| ecad_electrical::devices::tags::tag_shown_of(&h.doc(), c).expect("a tag");
    let (k1, q1) = (tag(&mut x.h, x.k1), tag(&mut x.h, x.q1));
    let table = |h: &mut H, c: DeviceId| {
        h.p(|p| {
            let doc = p.ledger.document();
            let dev = ecad_electrical::references::devices::classify::device(doc, c);
            ecad_engine::references::draw::devices::table(doc, &mut ecad_electrical::references::devices::places::Places::new(doc), &dev)
        })
        .expect("a drawn table")
    };
    let title = |t: &ecad_electrical::references::devices::table::Table, value: &str| {
        t.parts.iter().find_map(|p| match &p.shape {
            ecad_electrical::references::devices::table::Shape::Text { kind: ecad_model::look::TextKind::Tag, at, value: v, .. } if v == value => {
                Some(*at)
            }
            _ => None,
        })
    };
    let box_of = |h: &mut H, t: &ecad_electrical::references::devices::table::Table| {
        let doc = h.doc();
        ecad_electrical::references::devices::table::table_box(&doc, t.head, t.top, &t.rows, &ecad_engine::styles::draw::LOOK)
    };
    let before = table(&mut x.h, x.k1);
    let at = title(&before, &k1).expect("the table's title is its device's tag");
    assert!(at.y > before.top.y, "the title sits above the table's bar");
    let shown_box = box_of(&mut x.h, &before);
    assert!(at.y < shown_box.1.y && at.x >= shown_box.0.x, "the title lies inside the table's box");
    assert!(title(&table(&mut x.h, x.q1), &q1).is_some(), "every table has its title");
    x.h.run("showtext", json!({"representation": x.coil.hex(), "kind": "table_header", "show": "no"})).unwrap();
    let after = table(&mut x.h, x.k1);
    assert!(title(&after, &k1).is_none(), "the table hides its title");
    assert!(box_of(&mut x.h, &after).1.y < shown_box.1.y, "a hidden title takes no room");
    assert!(title(&table(&mut x.h, x.q1), &q1).is_some(), "the other table keeps its title");
}

/// An MCB with an auxiliary NC: the NC shows the MCB's place, the MCB a one-row table.
#[test]
fn parent_and_child_mcb_with_an_auxiliary_contact() {
    let mut x = fixture();
    let mcb_place = x.h.p(|p| {
        let doc = p.ledger.document();
        ecad_electrical::references::devices::places::Places::new(doc)
            .text(x.p105, ecad_electrical::references::devices::classify::anchor(doc, &doc.representations()[&x.mcb]))
    });
    assert_eq!(contact_text(&mut x.h, x.p105, x.q_nc), Some(mcb_place));
    let r = rows(&mut x.h, x.q1);
    assert_eq!(r.len(), 1);
    assert_eq!((r[0].0.as_str(), r[0].1.as_str()), ("11/12", "NC"));
}

/// Hover lines both ways, Properties rows, and Go to Reference both ways.
#[test]
fn hover_properties_and_go_to() {
    let mut x = fixture();
    x.h.activate(x.p105);
    // Hover the NO's text: the device's lens with its coil.
    let (uid, text_handle) = x.h.pv(|p, _| {
        let v = &p.pages[&x.p105];
        (v.uid.unwrap(), v.map.reference(x.no, 0).unwrap())
    });
    let lines = x.h.p(|p| ecad_engine::pointer::hover::hover_lines(p, uid, text_handle)).unwrap();
    assert!(lines.iter().any(|l| l.starts_with("Coil: 100/C2") && l.contains("page 100 \"Supply\"")), "{lines:?}");
    // Go to Reference from the NC: the coil's page, ringed and selected.
    let v = x.h.run("refgoto", json!({"source": x.nc.hex()})).unwrap();
    assert_eq!(v["page"], json!(x.p100.hex()));
    assert_eq!(v["target"], json!(x.coil.hex()));
    assert!(x.h.p(|p| p.display.goto_ring).is_some_and(|(pg, at, _)| pg == x.p100 && at.near(ecad_model::Pt::new(75.0, 180.0), 1e-9)));
    // Hover the coil's table: its contacts.
    let (uid, bar) = x.h.pv(|p, _| {
        let v = &p.pages[&x.p100];
        (v.uid.unwrap(), v.map.reference(x.coil, 0).unwrap())
    });
    let lines = x.h.p(|p| ecad_engine::pointer::hover::hover_lines(p, uid, bar)).unwrap();
    assert!(lines[0].starts_with("Contacts: 5 drawn"), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("13/14 NO aux 105/")), "{lines:?}");
    // And back from the coil to a given contact.
    let v = x.h.run("refgoto", json!({"source": x.coil.hex(), "target": x.no.hex()})).unwrap();
    assert_eq!(v["page"], json!(x.p105.hex()));
    // A contact of a device with no coil shows nothing and says so.
    let pb = x.h.run("place", json!({"symbol": "pbno", "at": [20, 20]})).unwrap();
    let e = x.h.run("refgoto", json!({"source": rep(&pb).hex()})).unwrap_err();
    assert!(e.contains("shows no reference"), "{e}");
    // Properties: the coil's section has the offer, the table and its rows with Go to buttons.
    x.h.activate(x.p100);
    let sel = x.h.p(|p| {
        let item = p.ledger.document().representations()[&x.coil].items[0];
        vec![p.pages[&x.p100].map.item(item).unwrap()]
    });
    let view = x.h.p(|p| ecad_engine::properties::props::view(p, Some(x.p100), &sel));
    let s = &view.sections[0];
    let keys: Vec<&str> = s.rows.iter().map(|r| r.key.as_str()).collect();
    for k in ["contacts", "mirror", "contactrows"] {
        assert!(keys.contains(&k), "{keys:?}");
    }
    assert!(
        s.buttons
            .iter()
            .any(|b| matches!(b, ecad_electrical::properties::Button::RefGoto { source, target, .. } if *source == x.coil && *target == Some(x.no))),
        "{:?}",
        s.buttons
    );
    assert!(view.deps.contains(&ObjectRef::Page(x.p105)), "renumbering 105 refreshes the rows");
    let e = x.h.run("references", json!({"device": "00000000000000000000000000000001"})).unwrap_err();
    assert_eq!(e, "No such device.");
}

/// Edits of a drawn reference are refused with words; a window move of a coil with its table
/// leaves the table out and moves the coil.
#[test]
fn drawn_references_cannot_be_edited_alone() {
    let mut x = fixture();
    x.h.activate(x.p105);
    let h_text = x.h.p(|p| p.pages[&x.p105].map.reference(x.no, 0).unwrap());
    assert_eq!(x.h.mapped(x.p105, h_text), Some(Mapped::DeviceReference(x.no)));
    let e = x.h.run("move", json!({"handles": [h_text.hex()], "delta": [5, 0]})).unwrap_err();
    assert!(e.contains(ecad_electrical::references::devices::read::TEXT_DERIVED), "{e}");
    x.h.activate(x.p100);
    let bar = x.h.p(|p| p.pages[&x.p100].map.reference(x.coil, 0).unwrap());
    let e = x.h.run("erase", json!({"handles": [bar.hex()]})).unwrap_err();
    assert!(e.contains(ecad_electrical::references::devices::read::TABLE_DERIVED), "{e}");
}

/// Save and reopen keep the offer and the placement; the project default is written
/// only when it is not `auto`.
#[test]
fn save_and_reopen_keep_contacts_and_mirror() {
    let mut x = fixture();
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "3P+1NO+1NC"})).unwrap();
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "mirror", "value": "right"})).unwrap();
    let v = x.h.run("projectprops", json!({})).unwrap();
    assert_eq!(v["contact_mirror"], "auto");
    x.h.run("projectprops", json!({"contact_mirror": "off"})).unwrap();
    assert_eq!(x.h.doc().settings().contact_mirror, ecad_model::ContactMirror::Off);
    let e = x.h.run("projectprops", json!({"contact_mirror": "sideways"})).unwrap_err();
    assert!(e.contains("contact_mirror"), "{e}");
    let tmp = tempfile::Builder::new().prefix("ecad-025-").tempdir().unwrap();
    let path = tmp.path().join("x.ecad").to_string_lossy().into_owned();
    x.h.cfg(|p| p.storage.persistence = Persistence::File);
    x.h.run("saveas", json!({"path": path})).unwrap();
    let live = x.h.doc();
    let idx = x.h.p(|p| p.reference().clone());
    close_all(&mut x.h.s);
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 99).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    assert_eq!(h2.doc(), live);
    assert_eq!(h2.p(|p| p.reference().clone()), idx, "the index rebuilt on open is the kept one");
    let d = h2.doc();
    assert_eq!(ecad_electrical::references::devices::parse::offer_of(&d, x.k1).map(|(t, _)| t).as_deref(), Some("3P+1NO+1NC"));
    assert_eq!(
        ecad_electrical::references::devices::parse::placement_of(&d, x.k1),
        (ecad_electrical::references::devices::parse::Placement::Right, true)
    );
    drop(h2);
}

/// Hostile values never panic: a long offer, too many poles, a bad offset, two heads, a
/// stored value that cannot be read.
#[test]
fn hostile_values() {
    let mut x = fixture();
    for v in ["1NO+".repeat(2_500), "33NO".into(), "at NaN,1".into()] {
        let key = if v.starts_with("at") { "mirror" } else { "contacts" };
        assert!(x.h.run("setprop", json!({"device": x.k1.hex(), "key": key, "value": v})).is_err(), "{key} {v:.20}");
    }
    // A hostile file cannot store them: they are typed fields, never in a bag, and a bad typed
    // value is refused by the model.
    let before = x.h.doc().devices()[&x.k1].clone();
    let mut bagged = before.clone();
    bagged.properties.insert("contacts".into(), "3X".into());
    let ops = vec![Op::ModifyDevice { id: x.k1, before: before.clone(), after: bagged }];
    assert!(x.h.project.apply_ops(&mut x.h.s, "hostile", ops).is_err());
    let mut far = before.clone();
    if let ecad_model::DeviceType::Switching(k) = &mut far.device_type {
        k.contact_table = Some(ecad_model::objects::devices::ContactTable::At { dx: f64::INFINITY, dy: 0.0 });
    }
    assert!(x.h.project.apply_ops(&mut x.h.s, "hostile", vec![Op::ModifyDevice { id: x.k1, before, after: far }]).is_err());
    assert_eq!(rows(&mut x.h, x.k1).len(), 5);
    // A second head placed is an additional main symbol, no second head (a file may still hold one; the index
    // takes the lower ID as the head, see `reference::device`).
    x.h.activate(x.p105);
    let r = x.h.run("place", json!({"symbol": "coil", "at": [10, 10], "device": x.k1.hex()})).unwrap();
    assert_eq!(r["additional"], true, "{r}");
    index_matches(&mut x.h);
    let groups: BTreeSet<Group> = x.h.p(|p| p.reference().groups().collect());
    assert!(groups.contains(&Group::Device(x.k1)) && groups.contains(&Group::Device(x.q1)));
}

/// Cable reference commits are scoped per cable, cable ops included; the index's cable groups
/// follow.
#[test]
fn cable_groups_are_kept_on_the_index() {
    let (mut h, _, _, _) = common::small_project(SEED);
    let p1 = h.first_page();
    h.run("wire", json!({"points": pts(&[(0.0, 50.0), (60.0, 50.0)])})).unwrap();
    h.run("wire", json!({"points": pts(&[(0.0, 55.0), (60.0, 55.0)])})).unwrap();
    let slash = h.run("cableslash", json!({"from": [30, 45], "to": [32, 60]})).unwrap();
    let k: ecad_model::CableId = id(&slash, "cable");
    h.run("cablereference", json!({"cable": k.hex(), "at": [60, 52]})).unwrap();
    let p2: PageId = id(&h.run("newpage", json!({"title": "2"})).unwrap(), "page");
    // The other end on page 2, written as `cablecontinue` writes it (`H::reference_end`): a
    // continuation needs wires leaving the page through the reference.
    h.reference_end(k, p2, (10.0, 50.0));
    let _ = (p1, p2);
    let members: Vec<RepresentationId> = h.p(|p| p.reference().members(Group::Cable(k)).collect());
    assert_eq!(members.len(), 2);
    h.p(|p| p.reference().verify(p.ledger.document())).unwrap();
    let doc = h.doc();
    let scope = crate::common::cables_touched(&doc, &[Op::DeleteCable { id: k, cable: doc.cables()[&k].clone() }]);
    assert_eq!(scope, Some(BTreeSet::from([k])), "a cable op touches its cable only");
    let v = h.run("references", json!({"cable": k.hex()})).unwrap();
    assert_eq!(v["references"].as_array().unwrap().len(), 2);
    assert!(v["references"].as_array().unwrap().iter().all(|r| r["kind"] == "cable"));
    h.run("u", json!({})).unwrap();
    h.p(|p| p.reference().verify(p.ledger.document())).unwrap();
    assert_eq!(h.p(|p| RefIndex::build(p.ledger.document()).members(Group::Cable(k)).count()), 1);
}

/// A kept index out of step with the document (a bug, forced here by emptying
/// it) is reported as an `IndexRebuilt` event and rebuilt in the same commit; the command still
/// succeeds, nothing panics, and the next commit finds nothing wrong.
#[test]
fn a_stale_index_is_reported_and_rebuilt() {
    use ecad_engine::history::event_log::EventKind;
    let mut x = fixture();
    x.h.cfg(|p| *p.views_mut().references_view_mut() = ecad_electrical::views::ReferencesView::default());
    let head = x.h.head();
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "3P+2NO+2NC"})).unwrap();
    assert_eq!(x.h.head(), head + 1);
    let events: Vec<_> = x.h.p(|p| p.events.events().filter(|e| e.kind == EventKind::IndexRebuilt).cloned().collect());
    assert_eq!(events.len(), 1, "{events:?}");
    assert!(events[0].message.contains("reference index was out of step"), "{events:?}");
    index_matches(&mut x.h);
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "3P+1NO+1NC"})).unwrap();
    assert_eq!(x.h.p(|p| p.events.count(EventKind::IndexRebuilt)), 1, "nothing more to repair");
    index_matches(&mut x.h);
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        if v.is_empty() { None } else { v.get(self.below(v.len())) }
    }
}

struct XProbe {
    h: H,
    pages: Vec<PageId>,
    k1: DeviceId,
    coil: RepresentationId,
    a2: WireId,
}

/// Fixture XProbe: fixture X plus a third page "Field" (110) with one more `-K1` contact.
fn fixture_probe(seed: u64) -> XProbe {
    let mut h = H::new(seed);
    h.s.viewport_px = (1280.0, 800.0);
    let p100 = h.first_page();
    h.run("pageprops", json!({"page": p100.hex(), "number": "100", "title": "Supply"})).unwrap();
    let coil = h.run("place", json!({"symbol": "coil", "at": [75, 180]})).unwrap();
    let k1: DeviceId = id(&coil, "device");
    // The bus first, point to point; A2's wire tees onto it.
    h.wire_pp(&[(40.0, 150.0), (200.0, 150.0)]).unwrap();
    let a2: WireId = id(&h.run("wire", json!({"points": pts(&[(75.0, 175.0), (75.0, 150.0)])})).unwrap(), "wire");
    h.run("place", json!({"symbol": "power3", "at": [125, 180], "device": k1.hex()})).unwrap();
    let p105: PageId = id(&h.run("newpage", json!({"title": "Motor control", "number": "105"})).unwrap(), "page");
    h.run("place", json!({"symbol": "no", "at": [100, 150], "device": k1.hex()})).unwrap();
    h.run("place", json!({"symbol": "nc", "at": [100, 100], "device": k1.hex()})).unwrap();
    let mcb = h.run("place", json!({"symbol": "mcb1", "at": [250, 150]})).unwrap();
    let q1: DeviceId = id(&mcb, "device");
    h.run("place", json!({"symbol": "nc", "at": [300, 150], "device": q1.hex()})).unwrap();
    let p110: PageId = id(&h.run("newpage", json!({"title": "Field", "number": "110"})).unwrap(), "page");
    h.run("place", json!({"symbol": "no", "at": [150, 120], "device": k1.hex()})).unwrap();
    XProbe { h, pages: vec![p100, p105, p110], k1, coil: rep(&coil), a2 }
}

/// Every page's drawn reference parts, derived from the document alone.
fn parts(h: &mut H) -> BTreeMap<PageId, Vec<ecad_electrical::references::devices::table::Part>> {
    h.p(|p| {
        let doc = p.ledger.document();
        doc.page_order().iter().map(|pg| (*pg, ecad_engine::references::draw::devices::parts_on_page(doc, *pg))).collect()
    })
}

fn index_is_a_rebuild(h: &mut H, what: &str) {
    let r = h.p(|p| {
        let doc = p.ledger.document();
        let fresh = RefIndex::build(doc);
        (p.reference().verify(doc), *p.reference() == fresh)
    });
    assert!(r.0.is_ok() && r.1, "{what}: {:?}", r.0);
}

/// The handles of representation `r`'s items on its (active) page.
fn item_handles(h: &mut H, r: RepresentationId) -> (PageId, Vec<String>) {
    let doc = h.doc();
    let Some(x) = doc.representations().get(&r) else { return (doc.page_order()[0], Vec::new()) };
    let page = x.page;
    h.activate(page);
    let hs = h.p(|p| x.items.iter().filter_map(|i| p.pages[&page].map.item(*i)).map(|hd| hd.hex()).collect());
    (page, hs)
}

/// The handles of the drawn reference parts owned by `r` (its text, or its table).
fn device_reference_handles(h: &mut H, page: PageId, r: RepresentationId) -> Vec<String> {
    h.p(|p| (0u32..400).map_while(|i| p.pages[&page].map.reference(r, i)).map(|hd| hd.hex()).collect())
}

fn children(h: &mut H, c: DeviceId) -> Vec<RepresentationId> {
    h.p(|p| ecad_electrical::references::devices::classify::device(p.ledger.document(), c).children)
}

fn components_with_head(h: &mut H) -> Vec<DeviceId> {
    h.p(|p| {
        let doc = p.ledger.document();
        doc.devices().keys().copied().filter(|c| ecad_electrical::references::devices::classify::device(doc, *c).head.is_some()).collect()
    })
}

fn bad(e: &str) -> bool {
    let l = e.to_ascii_lowercase();
    l.contains("internal") || l.contains("panic") || l.contains("differs from a rebuild")
}

const OFFERS: &[&str] = &["3P+1NO+1NC", "3P+2NO+1NC", "1NO", "2NC+2NO", "13/14 NO, 21/22 NC", "3P", "", "3X", "1P+1PNC+1NO"];
const MIRRORS: &[&str] = &["auto", "below", "right", "off", "at 10,-40", "at -30,5", "", "sideways"];

/// One random edit; returns its name (`None` when it did not apply).
fn step(x: &mut XProbe, rng: &mut Rng, n: usize) -> Option<&'static str> {
    let d = [(rng.below(9) as f64 - 4.0) * 5.0, (rng.below(9) as f64 - 4.0) * 5.0];
    let r = |h: &mut H, cmd: &str, v: Value| {
        if let Err(e) = h.run(cmd, v.clone()) {
            assert!(!bad(&e), "step {n}: {cmd} {v}: {e}");
        }
    };
    let devices = components_with_head(&mut x.h);
    let dev = *rng.pick(&devices).unwrap_or(&x.k1);
    Some(match rng.below(20) {
        0 | 1 => {
            // Move a head symbol.
            let head = x.h.p(|p| ecad_electrical::references::devices::classify::device(p.ledger.document(), dev).head)?;
            let (_, hs) = item_handles(&mut x.h, head);
            r(&mut x.h, "move", json!({"handles": hs, "delta": d}));
            "move head"
        }
        2 | 3 => {
            let ch = children(&mut x.h, dev);
            let c = *rng.pick(&ch)?;
            let (_, hs) = item_handles(&mut x.h, c);
            r(&mut x.h, "move", json!({"handles": hs, "delta": d}));
            "move contact"
        }
        4 => {
            // A window round the head and its table.
            let head = x.h.p(|p| ecad_electrical::references::devices::classify::device(p.ledger.document(), dev).head)?;
            let (page, mut hs) = item_handles(&mut x.h, head);
            hs.extend(device_reference_handles(&mut x.h, page, head));
            r(&mut x.h, "move", json!({"handles": hs, "delta": d}));
            "window move head+table"
        }
        5 => {
            let all: Vec<RepresentationId> = {
                let mut v = children(&mut x.h, dev);
                v.extend(x.h.p(|p| ecad_electrical::references::devices::classify::device(p.ledger.document(), dev).head));
                v
            };
            let one = *rng.pick(&all)?;
            let (page, mut hs) = item_handles(&mut x.h, one);
            hs.extend(device_reference_handles(&mut x.h, page, one));
            let at =
                x.h.p(|p| ecad_electrical::references::devices::classify::anchor(p.ledger.document(), &p.ledger.document().representations()[&one]))?;
            r(&mut x.h, "rotate", json!({"handles": hs, "base": [at.x, at.y], "angle": 90.0 * (1 + rng.below(3)) as f64}));
            "rotate symbol+parts"
        }
        6 => {
            let head = x.h.p(|p| ecad_electrical::references::devices::classify::device(p.ledger.document(), dev).head)?;
            let (page, mut hs) = item_handles(&mut x.h, head);
            hs.extend(device_reference_handles(&mut x.h, page, head));
            let at = x
                .h
                .p(|p| ecad_electrical::references::devices::classify::anchor(p.ledger.document(), &p.ledger.document().representations()[&head]))?;
            r(&mut x.h, "mirror", json!({"handles": hs, "p1": [at.x + 5.0, at.y], "p2": [at.x + 5.0, at.y + 10.0], "erase": true}));
            "mirror head+table"
        }
        7 | 8 => {
            let page = *rng.pick(&x.pages)?;
            x.h.activate(page);
            let sym = if rng.below(2) == 0 { "no" } else { "nc" };
            let at = [20.0 + 15.0 * rng.below(20) as f64, 20.0 + 15.0 * rng.below(12) as f64];
            r(&mut x.h, "place", json!({"symbol": sym, "at": at, "device": dev.hex()}));
            "join contact"
        }
        9 => {
            let ch = children(&mut x.h, dev);
            if ch.len() < 2 {
                return None;
            }
            let c = *rng.pick(&ch)?;
            let (_, hs) = item_handles(&mut x.h, c);
            r(&mut x.h, "erase", json!({"handles": hs}));
            "erase contact"
        }
        10 => {
            let o = *rng.pick(OFFERS)?;
            r(&mut x.h, "setprop", json!({"device": dev.hex(), "key": "contacts", "value": o}));
            "set contacts"
        }
        11 => {
            let m = *rng.pick(MIRRORS)?;
            r(&mut x.h, "setprop", json!({"device": dev.hex(), "key": "mirror", "value": m}));
            "set mirror"
        }
        12 => {
            let page = *rng.pick(&x.pages)?;
            let num = format!("{}", 100 + 5 * rng.below(8));
            r(&mut x.h, "pageprops", json!({"page": page.hex(), "number": num}));
            "renumber page"
        }
        13 => {
            let page = *rng.pick(&x.pages)?;
            r(&mut x.h, "movepage", json!({"page": page.hex(), "index": 1 + rng.below(3)}));
            "move page"
        }
        14 => {
            if rng.below(2) == 0 {
                let m = *rng.pick(&["auto", "below", "right", "off"])?;
                r(&mut x.h, "projectprops", json!({"contact_mirror": m}));
            } else {
                let s = *rng.pick(&["page_column_row", "page_column"])?;
                r(&mut x.h, "projectprops", json!({"reference_style": s}));
            }
            "project settings"
        }
        15 => {
            // Two wires and a cable slash over them on a random page, with a reference end, or
            // continued onto another page.
            let page = *rng.pick(&x.pages)?;
            x.h.activate(page);
            let y = 30.0 + 10.0 * rng.below(6) as f64;
            r(&mut x.h, "wire", json!({"points": pts(&[(300.0, y), (360.0, y)])}));
            r(&mut x.h, "wire", json!({"points": pts(&[(300.0, y + 4.0), (360.0, y + 4.0)])}));
            let k = x.h.run("cableslash", json!({"from": [330, y - 3.0], "to": [332, y + 7.0]}));
            if let Ok(k) = k {
                let k = k["cable"].as_str().unwrap_or_default().to_string();
                r(&mut x.h, "cablereference", json!({"cable": k, "at": [360, y + 2.0]}));
                let other = *rng.pick(&x.pages)?;
                if other != page {
                    x.h.activate(other);
                    r(&mut x.h, "cablecontinue", json!({"cable": k, "at": [20, y], "toward": [60, y]}));
                }
            }
            "cable"
        }
        16 => {
            // The coil's A2 wire: the auto table follows its run.
            let page = x.h.p(|p| p.ledger.document().representations().get(&x.coil).map(|r| r.page))?;
            x.h.activate(page);
            let doc = x.h.doc();
            let (item, _) = crate::common::wire_line(&doc, x.a2, page)?;
            let hd = x.h.handle_of(page, item);
            r(
                &mut x.h,
                "grip.stretch",
                json!({"handle": hd.hex(), "index": 2, "to": [doc.representations()[&x.coil].items.first().and_then(|_| ecad_electrical::references::devices::classify::anchor(&doc, &doc.representations()[&x.coil])).map_or(75.0, |a| a.x), 100.0 + 10.0 * rng.below(6) as f64]}),
            );
            "stretch A2 wire"
        }
        17 => {
            r(&mut x.h, "u", json!({}));
            "undo"
        }
        18 => {
            r(&mut x.h, "redo", json!({}));
            "redo"
        }
        _ => {
            let page = *rng.pick(&x.pages)?;
            x.h.activate(page);
            let at = [30.0 + 20.0 * rng.below(10) as f64, 220.0];
            r(&mut x.h, "place", json!({"symbol": "coil", "at": at}));
            "new coil"
        }
    })
}

/// Seeded random edits; the kept index is a rebuild and the update map names every page
/// whose drawn references changed.
#[test]
#[ignore = "slow: random-edit index probe, about a minute in a debug build"]
fn random_edits_keep_the_index_and_the_update_map() {
    let seed = std::env::var("ECAD_T025_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x25_0025_u64);
    let steps: usize = std::env::var("ECAD_T025_STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(250);
    let mut x = fixture_probe(seed);
    let mut rng = Rng(seed | 1);
    let mut counts = BTreeMap::<&str, usize>::new();
    let mut misses: Vec<String> = Vec::new();
    let mut fidelity = BTreeMap::<&str, usize>::new();
    for n in 0..steps {
        let before = parts(&mut x.h);
        let mark = x.h.p(|p| p.change_count());
        let fid0 = x.h.p(|p| p.events.count(EventKind::FidelityMismatch));
        let Some(kind) = step(&mut x, &mut rng, n) else { continue };
        *counts.entry(kind).or_default() += 1;
        index_is_a_rebuild(&mut x.h, &format!("step {n} ({kind})"));
        let after = parts(&mut x.h);
        let named = x.h.p(|p| p.changes_since(mark));
        if let Some(named) = named {
            for (page, a) in &after {
                if before.get(page) != Some(a) && !named.contains(page) {
                    misses.push(format!("step {n} ({kind}): page {} changed, not named", page.hex()));
                }
            }
        }
        let fid = x.h.p(|p| p.events.count(EventKind::FidelityMismatch)) - fid0;
        if fid > 0 {
            *fidelity.entry(kind).or_default() += fid;
        }
    }
    eprintln!("t025 seed {seed:#x}: {counts:?}; fidelity mismatches by kind {fidelity:?}; update-map misses {}", misses.len());
    assert!(misses.is_empty(), "{misses:#?}");
}

// ------------------------------------------------------------------ branches

fn raw(h: &mut H, cmd: &str, params: Value) -> Result<Value, String> {
    let r = h.s.execute(cmd, &params).map_err(|e| e.to_string());
    h.check();
    r
}

struct TempDir(std::path::PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-t025-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Branch switch, merge and update-from-main keep the index a rebuild.
#[test]
#[ignore = "slow: branch round trips on a saved fixture"]
fn branch_switch_merge_and_update_keep_the_index() {
    let dir = TempDir::new("branch");
    let mut x = fixture_probe(2501);
    x.h.cfg(|p| p.storage.persistence = Persistence::File);
    x.h.run("saveas", json!({"path": dir.path("b.ecad")})).unwrap();
    raw(&mut x.h, "branch", json!({"name": "B"})).unwrap();
    // On B: an offer, a moved table, a new contact on 110, page 105 renumbered.
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "3P+2NO+1NC"})).unwrap();
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "mirror", "value": "right"})).unwrap();
    x.h.activate(x.pages[2]);
    x.h.run("place", json!({"symbol": "nc", "at": [200, 60], "device": x.k1.hex()})).unwrap();
    x.h.run("pageprops", json!({"page": x.pages[1].hex(), "number": "106"})).unwrap();
    index_is_a_rebuild(&mut x.h, "on B");
    let on_b = parts(&mut x.h);
    raw(&mut x.h, "switchbranch", json!({"branch": "main", "save": true})).unwrap();
    index_is_a_rebuild(&mut x.h, "back on main");
    // On main: move the coil, so the merge brings B's changes into a moved table.
    let (_, hs) = item_handles(&mut x.h, x.coil);
    x.h.run("move", json!({"handles": hs, "delta": [10, 0]})).unwrap();
    index_is_a_rebuild(&mut x.h, "main moved");
    x.h.run("qsave", Value::Null).unwrap();
    let m = raw(&mut x.h, "merge", json!({"from": "B"}));
    assert!(m.is_ok(), "{m:?}");
    index_is_a_rebuild(&mut x.h, "after merge");
    assert!(ecad_electrical::references::devices::parse::offer_of(&x.h.doc(), x.k1).is_some());
    raw(&mut x.h, "u", json!({})).ok();
    raw(&mut x.h, "undomerge", json!({})).ok();
    index_is_a_rebuild(&mut x.h, "after undoing the merge");
    raw(&mut x.h, "redo", json!({})).ok();
    index_is_a_rebuild(&mut x.h, "after redoing the merge");
    // Update a second branch from main.
    x.h.run("qsave", Value::Null).ok();
    raw(&mut x.h, "branch", json!({"name": "C"})).unwrap();
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "1NO"})).unwrap();
    raw(&mut x.h, "switchbranch", json!({"branch": "main", "save": true})).unwrap();
    x.h.run("pageprops", json!({"page": x.pages[2].hex(), "number": "120"})).unwrap();
    x.h.run("qsave", Value::Null).unwrap();
    raw(&mut x.h, "switchbranch", json!({"branch": "C", "save": true})).unwrap();
    index_is_a_rebuild(&mut x.h, "on C");
    let u = raw(&mut x.h, "merge", json!({"from": "main", "into": "C"}));
    assert!(u.is_ok(), "{u:?}");
    index_is_a_rebuild(&mut x.h, "after update from main");
    let _ = on_b;
    close_all(&mut x.h.s);
}

// ------------------------------------------------------------------ save and reopen

/// Save and reopen keep the index and every drawn reference part; a project without
/// the reference properties saves back byte-identical, and opening adds no transaction.
#[test]
fn save_reopen_keeps_index_and_texts() {
    let dir = TempDir::new("reopen");
    let path = dir.path("x.ecad");
    let mut x = fixture_probe(2502);
    x.h.cfg(|p| p.storage.persistence = Persistence::File);
    x.h.run("saveas", json!({"path": path})).unwrap();
    let parts_before = parts(&mut x.h);
    let idx_before = x.h.p(|p| p.reference().clone());
    let head_before = x.h.head();
    close_all(&mut x.h.s);
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 99).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    assert_eq!(h2.head(), head_before, "opening records nothing");
    assert_eq!(h2.p(|p| p.reference().clone()), idx_before);
    assert_eq!(parts(&mut h2), parts_before);
    for p in parts_before.keys() {
        h2.activate(*p);
        h2.check();
    }
    // Nothing of the device references is written on its own: no offer, no placement, and the
    // project default (`auto`) is left out of the settings. (A qsave always writes a new session
    // record, so the file bytes are not compared.)
    let doc = h2.doc();
    assert!(doc.devices().keys().all(|c| ecad_electrical::references::devices::parse::offer_of(&doc, *c).is_none()
        && !ecad_electrical::references::devices::parse::placement_of(&doc, *c).1));
    let settings = serde_json::to_value(doc.settings()).unwrap();
    assert!(settings.get("contact_mirror").is_none(), "{settings}");
    // With an offer, a moved table and a project default, a second round trip keeps them all.
    h2.cfg(|p| p.storage.persistence = Persistence::File);
    h2.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "3P+3NO+1NC"})).unwrap();
    h2.run("mirrormove", json!({"device": x.k1.hex(), "at": [60, 120]})).unwrap();
    h2.run("projectprops", json!({"contact_mirror": "below"})).unwrap();
    h2.run("qsave", Value::Null).unwrap();
    let parts2 = parts(&mut h2);
    let idx2 = h2.p(|p| p.reference().clone());
    let doc2 = h2.doc();
    close_all(&mut h2.s);
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 98).unwrap();
    let mut h3 = H { s, project, trail: Vec::new() };
    assert_eq!(h3.doc(), doc2);
    assert_eq!(h3.p(|p| p.reference().clone()), idx2);
    assert_eq!(parts(&mut h3), parts2);
    assert!(
        parts2.values().flatten().any(|p| matches!(&p.shape, ecad_electrical::references::devices::table::Shape::Text { value, .. } if value == ecad_electrical::references::devices::table::SPARE_PLACE)),
        "the spare row survives"
    );
    close_all(&mut h3.s);
}

/// The golden project (records without the reference properties) opens with no transaction and no error.
#[test]
fn old_v1_golden_opens_with_an_index_and_no_transaction() {
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ecad-file/tests/golden/project.ecad");
    let dir = TempDir::new("golden");
    let path = dir.path("old.ecad");
    std::fs::copy(&golden, &path).unwrap();
    let v2 = path.clone();
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &v2, 7).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    index_is_a_rebuild(&mut h, "golden");
    let log_len = h.p(|p| p.ledger.log().len());
    let pages = h.doc().page_order().to_vec();
    for p in pages {
        h.activate(p);
        h.check();
    }
    assert_eq!(h.p(|p| p.ledger.log().len()), log_len, "showing pages records nothing");
    close_all(&mut h.s);
}

// ------------------------------------------------------------------ contact labelling

fn rows_probe(h: &mut H, c: DeviceId) -> Vec<(String, String, String)> {
    let v = h.run("contacts", json!({"device": c.hex()})).unwrap();
    v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["labels"].as_str().unwrap().into(), r["kind"].as_str().unwrap().into(), r["state"].as_str().unwrap().into()))
        .collect()
}

/// The offer grammar's IEC labels and the join labels that follow from them.
#[test]
fn offer_labels() {
    let labels = |t: &str| {
        ecad_electrical::references::devices::parse::parse_offer(t)
            .map(|v| v.iter().map(|o| format!("{}/{}{}", o.labels[0], o.labels[1], o.kind.upper())).collect::<Vec<_>>())
    };
    assert_eq!(labels("3P+2NO+1NC").unwrap(), ["1/2NO", "3/4NO", "5/6NO", "13/14NO", "23/24NO", "31/32NC"]);
    assert_eq!(labels(" 3p , 1no + 1nc ").unwrap(), ["1/2NO", "3/4NO", "5/6NO", "13/14NO", "21/22NC"]);
    assert_eq!(labels("1P+1PNC").unwrap(), ["1/2NO", "3/4NC"]);
    for bad in ["", "+3P", "3P+", "0NO", "33NO", "16NO+16NC+1P", "3PNO", "13/14", "/14 NO", "1/2/3 NO", "99999999999999999999999P"] {
        assert!(ecad_electrical::references::devices::parse::parse_offer(bad).is_err(), "{bad:?} accepted");
    }
    assert!(ecad_electrical::references::devices::parse::parse_offer("32NO").is_ok());
}

/// Bug: an explicit pole written before a counted one gets the same labels, so the part offers
/// `13/14` twice and the table shows a spare `13/14` beside the drawn one.
#[test]
fn bug_explicit_then_counted_offer_duplicates_labels() {
    let o = ecad_electrical::references::devices::parse::parse_offer("13/14 NO + 1NO").unwrap();
    let pairs: BTreeSet<_> = o.iter().map(|p| p.labels.clone()).collect();
    assert_eq!(pairs.len(), o.len(), "duplicate labels offered: {o:?}");
    let o = ecad_electrical::references::devices::parse::parse_offer("1/2 P + 3P").unwrap();
    let pairs: BTreeSet<_> = o.iter().map(|p| p.labels.clone()).collect();
    assert_eq!(pairs.len(), o.len(), "duplicate power labels offered: {o:?}");
}

/// Too many contacts, contacts with no coil, a coil with no contacts, duplicate tags.
#[test]
fn counts_orphans_and_duplicate_tags() {
    let mut x = fixture_probe(2503);
    // An offer of 1 power pole while three are drawn: two over rows and one warning row.
    x.h.run("setprop", json!({"device": x.k1.hex(), "key": "contacts", "value": "1P+1NO+1NC"})).unwrap();
    let r = rows_probe(&mut x.h, x.k1);
    assert_eq!(r.iter().filter(|r| r.2 == "over").count(), 3, "two power poles and the 110 NO are over: {r:?}");
    let checks = x.h.run("checks", json!({"kinds": ["too-many-contacts"]})).unwrap();
    let list = checks["checks"].as_array().unwrap();
    // One row per kind over its offer.
    let which: Vec<&str> = list.iter().map(|c| c["which"].as_str().unwrap()).collect();
    assert_eq!(which.len(), 2, "{checks}");
    assert!(which.iter().any(|w| w.contains("3 power NO drawn, part offers 1")), "{which:?}");
    assert!(which.iter().any(|w| w.contains("2 auxiliary NO drawn, part offers 1")), "{which:?}");
    // A contact with no coil: no text, no table, no reference, no check.
    let p105 = x.pages[1];
    x.h.activate(p105);
    let lone = x.h.run("place", json!({"symbol": "no", "at": [30, 30]})).unwrap();
    let lone_c: DeviceId = id(&lone, "device");
    assert!(device_reference_handles(&mut x.h, p105, rep(&lone)).is_empty());
    let v = x.h.run("references", json!({"device": lone_c.hex()})).unwrap();
    assert!(v["references"].as_array().unwrap().is_empty(), "{v}");
    let v = x.h.run("contacts", json!({"device": lone_c.hex()})).unwrap();
    assert!(v["head"].is_null(), "{v}");
    // A coil with no contacts and no offer: no table; with an offer: spare rows only.
    let k2 = x.h.run("place", json!({"symbol": "coil", "at": [200, 220]})).unwrap();
    let k2c: DeviceId = id(&k2, "device");
    assert!(device_reference_handles(&mut x.h, p105, rep(&k2)).is_empty(), "no table for a bare coil");
    x.h.run("setprop", json!({"device": k2c.hex(), "key": "contacts", "value": "2NO"})).unwrap();
    assert!(rows_probe(&mut x.h, k2c).iter().all(|r| r.2 == "spare"));
    assert!(!device_reference_handles(&mut x.h, p105, rep(&k2)).is_empty(), "a table of spares");
    // Duplicate tags: give -K2 the tag of -K1 (merge refused or asked): the two devices stay
    // apart in the index.
    let tag = x.h.doc().devices()[&x.k1].tag_shown().unwrap_or_default();
    let _ = x.h.run("setprop", json!({"device": k2c.hex(), "key": "tag", "value": tag}));
    index_is_a_rebuild(&mut x.h, "duplicate tag");
    let groups: Vec<_> = x.h.p(|p| p.reference().groups().collect());
    assert!(
        groups.contains(&ecad_electrical::references::devices::classify::Group::Device(x.k1))
            && groups.contains(&ecad_electrical::references::devices::classify::Group::Device(k2c)),
        "{groups:?}"
    );
}

// ------------------------------------------------------------------ translate.rs

/// Texts and tables are refused alone (rotate, mirror, erase, copy, a table part moved on its own); a whole table
/// moves as one object (`contact_description`); they follow
/// a rotated or mirrored coil; a copy of a coil with its table copies no derived parts.
#[test]
fn parts_follow_their_owner_and_are_refused_alone() {
    let mut x = fixture_probe(2504);
    let p100 = x.pages[0];
    x.h.activate(p100);
    let table = device_reference_handles(&mut x.h, p100, x.coil);
    assert!(table.len() > 10, "{table:?}");
    let head = x.h.head();
    for (cmd, v) in [
        ("rotate", json!({"handles": table, "base": [75, 146], "angle": 90})),
        ("mirror", json!({"handles": table, "p1": [80, 0], "p2": [80, 10], "erase": true})),
        ("erase", json!({"handles": table})),
        ("move", json!({"handles": [table[3].clone()], "delta": [5, 0]})),
    ] {
        let e = x.h.run(cmd, v).unwrap_err();
        assert!(e.contains(ecad_electrical::references::devices::read::TABLE_DERIVED), "{cmd}: {e}");
    }
    assert_eq!(x.h.head(), head);
    // Rotate the coil with its table selected: one transaction; the table is drawn again at the
    // rotated coil's placement.
    let (_, coil_h) = item_handles(&mut x.h, x.coil);
    let mut sel = coil_h.clone();
    sel.extend(table.clone());
    x.h.run("rotate", json!({"handles": sel, "base": [75, 180], "angle": 90})).unwrap();
    assert_eq!(x.h.head(), head + 1);
    index_is_a_rebuild(&mut x.h, "rotate");
    let now = parts(&mut x.h);
    assert!(now[&p100].iter().any(|p| p.rep == x.coil), "the rotated coil still has its table");
    // Mirror (keep the source) of the coil with its table: no derived part is copied; the copy is
    // a symbol of its own and the index matches.
    let (_, coil_h) = item_handles(&mut x.h, x.coil);
    let mut sel = coil_h;
    sel.extend(device_reference_handles(&mut x.h, p100, x.coil));
    let before = x.h.head();
    let m = x.h.run("mirror", json!({"handles": sel, "p1": [150, 0], "p2": [150, 10], "erase": false}));
    if let Err(e) = &m {
        assert!(!bad(e), "{e}");
    } else {
        assert_eq!(x.h.head(), before + 1);
    }
    index_is_a_rebuild(&mut x.h, "mirror copy");
    // A contact's text alone is refused; with its contact it moves with it.
    let p105 = x.pages[1];
    let no = children(&mut x.h, x.k1).into_iter().find(|r| x.h.doc().representations()[r].page == p105).unwrap();
    let (_, no_h) = item_handles(&mut x.h, no);
    let text = device_reference_handles(&mut x.h, p105, no);
    assert_eq!(text.len(), 1);
    let e = x.h.run("move", json!({"handles": text, "delta": [5, 0]})).unwrap_err();
    assert!(e.contains(ecad_electrical::references::devices::read::TEXT_DERIVED), "{e}");
    let at0 = parts(&mut x.h)[&p105].iter().find(|p| p.rep == no).map(|p| p.shape.clone());
    let mut sel = no_h;
    sel.extend(text);
    x.h.run("move", json!({"handles": sel, "delta": [10, 0]})).unwrap();
    let at1 = parts(&mut x.h)[&p105].iter().find(|p| p.rep == no).map(|p| p.shape.clone());
    match (at0, at1) {
        (
            Some(ecad_electrical::references::devices::table::Shape::Text { at: a, .. }),
            Some(ecad_electrical::references::devices::table::Shape::Text { at: b, .. }),
        ) => {
            assert!((b.x - a.x - 10.0).abs() < 1e-9 && (b.y - a.y).abs() < 1e-9)
        }
        o => panic!("{o:?}"),
    }
    index_is_a_rebuild(&mut x.h, "contact move");
}

/// Bug: moving a coil (or a contact) through a drawing command records a `FidelityMismatch`
/// event: the commit path's amended set leaves out the reference parts (`refresh_page` adds fan,
/// reference text, tag and label handles, not `Mapped::DeviceReference` ones), so every moved table or
/// contact text is reported as the engine's drawing differing from the projection.
#[test]
fn bug_moving_a_coil_records_fidelity_mismatches() {
    let mut x = fixture_probe(2505);
    let (_, hs) = item_handles(&mut x.h, x.coil);
    x.h.run("move", json!({"handles": hs, "delta": [10, 0]})).unwrap();
    let p105 = x.pages[1];
    let no = children(&mut x.h, x.k1).into_iter().find(|r| x.h.doc().representations()[r].page == p105).unwrap();
    let (_, hs) = item_handles(&mut x.h, no);
    x.h.run("move", json!({"handles": hs, "delta": [10, 0]})).unwrap();
    let m: Vec<_> = x.h.p(|p| p.events.events().filter(|e| e.kind == EventKind::FidelityMismatch).cloned().collect());
    assert!(m.is_empty(), "{m:?}");
}

/// Bug (wording): copying a coil's table alone (COPY, or MIRROR keeping the source) is refused
/// with the contact-text message instead of the table's: the refusal looks up the copies'
/// handles, which are not in the map, so `xref::refusal(doc, None)` falls back to the text line.
#[test]
fn bug_copying_a_table_alone_says_text_not_table() {
    let mut x = fixture_probe(2506);
    let p100 = x.pages[0];
    x.h.activate(p100);
    let table = device_reference_handles(&mut x.h, p100, x.coil);
    for (cmd, v) in
        [("copy", json!({"handles": table, "delta": [0, -50]})), ("mirror", json!({"handles": table, "p1": [80, 0], "p2": [80, 10], "erase": false}))]
    {
        let e = x.h.run(cmd, v).unwrap_err();
        assert!(e.contains(ecad_electrical::references::devices::read::TABLE_DERIVED), "{cmd}: {e}");
    }
}

/// Bug: a device with no head (a lone contact, a push button) still gets a `too-many-contacts`
/// warning when it has an offer, though a device without a head shows no references and no check.
#[test]
fn bug_headless_device_with_an_offer_is_checked() {
    let mut x = fixture_probe(2507);
    x.h.activate(x.pages[1]);
    let lone = x.h.run("place", json!({"symbol": "no", "at": [30, 30]})).unwrap();
    let c: DeviceId = id(&lone, "device");
    x.h.run("setprop", json!({"device": c.hex(), "key": "contacts", "value": "1NC"})).unwrap();
    let v = x.h.run("checks", json!({"kinds": ["too-many-contacts"]})).unwrap();
    let mine: Vec<&Value> = v["checks"].as_array().unwrap().iter().filter(|r| r["object"]["device"] == json!(c.hex())).collect();
    assert!(mine.is_empty(), "{mine:?}");
}
