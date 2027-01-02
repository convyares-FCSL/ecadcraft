//! A stored value the program cannot use is a row of the Checks list naming the object, the field and the value, and
//! never only replaced (`docs/user/checks.md`, `value-unread`).

use crate::common::{H, small_project};
use ecad_electrical::checks::{Check, Kind, Object};
use ecad_model::document::sheet::SheetSpec;
use ecad_model::{Document, LocationId, ObjectRef, Op, PageId, PotentialId, StyleRef};
use serde_json::json;

fn set(object: ObjectRef, key: &str, value: &str) -> Op {
    Op::SetProperty { object, key: key.into(), before: None, after: Some(value.into()) }
}

/// Put `ops` in the project as another program or a merge would: past what the commands refuse.
fn put(h: &mut H, ops: Vec<Op>) {
    h.project.apply_ops(&mut h.s, "put", ops).unwrap();
}

/// The open rows of `kind`, the kept list equal to one built afresh.
fn rows(h: &mut H, kind: Kind) -> Vec<Check> {
    let doc = h.doc();
    let (kept, fresh) = h.cfg(|p| (p.checks().sorted(&doc), ecad_engine::project::engine_views().checks(&doc, p.tolerance).sorted(&doc)));
    assert!(kept == fresh, "the kept rows equal a rebuild");
    kept.into_iter().filter(|c| c.kind == kind).collect()
}

fn unread(h: &mut H) -> Vec<Check> {
    rows(h, Kind::ValueUnread)
}

/// The rows of a document changed in place, for what no op can store.
fn unread_in(doc: &Document) -> Vec<Check> {
    ecad_engine::checks::all(doc, 0.01).into_iter().filter(|c| c.kind == Kind::ValueUnread).collect()
}

#[test]
fn a_value_of_the_project_that_does_not_read_is_a_row_saying_what_is_used() {
    let (mut h, ..) = small_project(401);
    assert!(unread(&mut h).is_empty(), "nothing on a sound project");
    put(&mut h, vec![set(ObjectRef::Project, "revisions.columns", "rev, nonsense!")]);
    let found = unread(&mut h);
    assert_eq!(found.len(), 1);
    let said = found[0].which();
    assert!(said.contains("Project") && said.contains("\"rev, nonsense!\""), "{said}");
    h.run("undo", json!({})).unwrap();
    assert!(unread(&mut h).is_empty());
}

#[test]
fn a_blank_value_is_no_row() {
    let (mut h, ..) = small_project(402);
    put(&mut h, vec![set(ObjectRef::Project, "revisions.columns", " ")]);
    assert!(unread(&mut h).is_empty());
}

#[test]
fn a_value_of_a_device_or_a_page_names_it() {
    let (mut h, c1, ..) = small_project(403);
    let page = h.first_page();
    put(&mut h, vec![set(ObjectRef::Device(c1), "connector.half.separator", "too long")]);
    let found = unread(&mut h);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].object == Object::Device(c1) && found[0].which().contains("\"too long\""));
    let mut doc = h.doc();
    doc.edit_parts(|p| p.pages.get_mut(&page).unwrap().sheet = Some(SheetSpec { width: 1, ..SheetSpec::default() }));
    let found = unread_in(&doc);
    assert!(found.iter().any(|c| c.page == Some(page) && c.object == Object::None), "{found:?}");
}

#[test]
fn an_ignored_row_stays_ignored_until_the_value_changes() {
    let (mut h, c1, ..) = small_project(404);
    put(&mut h, vec![set(ObjectRef::Device(c1), "connector.half.separator", "too long")]);
    let finding = serde_json::to_value(unread(&mut h)[0].finding()).unwrap();
    h.run("ignorecheck", json!({"finding": finding})).unwrap();
    assert!(unread(&mut h).is_empty());
    let other = Op::SetProperty {
        object: ObjectRef::Device(c1),
        key: "connector.half.separator".into(),
        before: Some("too long".into()),
        after: Some("longer".into()),
    };
    put(&mut h, vec![other]);
    assert_eq!(unread(&mut h).len(), 1);
}

#[test]
fn a_setting_past_its_limits_is_a_row_and_the_limit_is_used() {
    let (mut h, ..) = small_project(405);
    let mut doc = h.doc();
    doc.edit_parts(|p| {
        p.settings.tag_padding = Some(200);
        p.settings.page_number_step = Some(4_000_000);
        p.settings.sheet = Some(SheetSpec { width: 1, ..SheetSpec::default() });
    });
    assert_eq!(unread_in(&doc).len(), 3, "{:?}", unread_in(&doc));
    for (value, used) in
        [("200", doc.tag_padding().min(ecad_model::naming::tag::MAX_PADDING).to_string()), ("4000000", doc.page_number_step().to_string())]
    {
        let row = unread_in(&doc).into_iter().find(|c| c.which().contains(value)).unwrap().which();
        assert!(row.contains(&format!("; {used} is used")), "{row}");
    }
}

/// A voltage or a rating that no command takes, and that every calculation would go by.
#[test]
fn a_potential_with_a_supply_that_cannot_be_is_a_row() {
    use ecad_model::connectivity::supply::Supply;
    use ecad_model::geometry::units::{Amps, Volts};
    let (mut h, ..) = small_project(408);
    let mut doc = h.doc();
    doc.edit_parts(|p| {
        let all = &mut p.settings.wiring.potentials;
        all[0].supply = Some(Supply::Dc { nominal: Volts(0.0) });
        all[1].supply = Some(Supply::Dc { nominal: Volts(24.0) });
        all[1].protected_at = Some(Amps(-16.0));
    });
    let names = [0, 1].map(|i| doc.settings().wiring.potentials[i].name.to_string());
    let said: Vec<String> = unread_in(&doc).iter().map(Check::which).collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.iter().any(|s| s.contains(&names[0]) && s.contains("0 V DC")), "{said:?}");
    assert!(said.iter().any(|s| s.contains(&names[1]) && s.contains("-16 A")), "{said:?}");
}

#[test]
fn a_potential_or_a_busbar_that_is_gone_is_a_row_on_the_wire() {
    let (mut h, _, _, w) = small_project(406);
    let mut doc = h.doc();
    doc.edit_parts(|p| {
        let wire = p.wires.get_mut(&w).unwrap();
        wire.potential = Some(PotentialId(0xBAD));
        wire.busbar = Some(ecad_model::DeviceId(0xBAD));
    });
    let found = unread_in(&doc);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|c| c.object == Object::Wire(w)));
}

#[test]
fn a_location_or_title_block_a_page_names_that_is_gone_is_a_row() {
    let (mut h, ..) = small_project(407);
    let page: PageId = h.first_page();
    let mut doc = h.doc();
    doc.edit_parts(|p| {
        let x = p.pages.get_mut(&page).unwrap();
        x.location = Some(LocationId(0xBAD));
        x.title_block = Some(StyleRef::Own(0xBAD));
    });
    let all = ecad_engine::checks::all(&doc, 0.01);
    for kind in [Kind::DesignationMissing, Kind::StyleUnknown] {
        assert_eq!(all.iter().filter(|c| c.kind == kind && c.page == Some(page)).count(), 1, "{kind:?}");
    }
}

#[test]
fn a_changed_row_of_the_cover_or_a_symbols_own_value_that_does_not_read_is_a_row() {
    let (mut h, ..) = small_project(408);
    let symbol = ecad_electrical::symbols::catalogue::symbol_named(&h.doc(), "coil").unwrap();
    let own = format!("symbol.{symbol}.rating");
    put(&mut h, vec![set(ObjectRef::Project, "cover.wire_colours", "bk\t1\tBlack\nbroken"), set(ObjectRef::Project, &own, &"9".repeat(5000))]);
    let found = unread(&mut h);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().any(|c| c.which().contains("\"broken\"")), "the line that does not read: {found:?}");
}
