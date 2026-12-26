//! A page and its report by command: `newpage {new_report}` makes both in one step, and `report {page}` changes what one page
//! shows and no other (docs/user/reports.md, "Change what a report lists").

use ecad_model::objects::report::{Lists, Place, WIRE_LIST};
use ecad_model::{PageId, ReportId};
use serde_json::{Value, json};

use crate::common::{H, id, small_project};

fn page(h: &mut H, params: Value) -> PageId {
    id(&h.run("newpage", params).unwrap(), "page")
}

fn shows(h: &mut H, page: PageId) -> ReportId {
    h.doc().pages()[&page].kind.report().unwrap()
}

#[test]
fn a_page_and_its_report_are_one_step() {
    let (mut h, ..) = small_project(50);
    let before = h.doc();
    let p = page(&mut h, json!({"new_report": {"filter": [{"test": {"contains": "K1"}}]}}));
    let d = h.doc();
    let r = &d.reports()[&d.pages()[&p].kind.report().unwrap()];
    let Lists::Wires(c) = &r.lists else { panic!("a list of wires") };
    assert!(c.filter[0].field.is_none(), "a line with no field is of any column");
    assert_eq!(d.pages()[&p].title.as_str(), "Wire list", "no other page has that title");
    h.run("undo", json!({})).unwrap();
    assert!(h.doc().reports().is_empty() && h.doc().pages().len() == before.pages().len());
    // Said twice, or with a report that is there, it is refused.
    assert!(h.run("newpage", json!({"report": "Wire list", "new_report": {}})).is_err());
    assert!(h.run("newpage", json!({"new_report": {"report": "Wire list"}})).is_err());
}

#[test]
fn updating_a_page_leaves_the_ready_made_list_and_the_other_pages() {
    let (mut h, ..) = small_project(51);
    let (one, two) = (page(&mut h, json!({"report": "Wire list"})), page(&mut h, json!({"report": "Wire list"})));
    let update = json!({"page": one.hex(), "sort": [{"field": "cross_section"}]});
    h.run("report", update.clone()).unwrap();
    assert!(shows(&mut h, one) != WIRE_LIST && shows(&mut h, two) == WIRE_LIST);
    assert!(!h.doc().reports().contains_key(&WIRE_LIST), "the ready-made list is as it is shipped");
    // The page's own report is changed in place, and the same choices again change nothing.
    let own = shows(&mut h, one);
    assert_eq!(h.run("report", update).unwrap()["changed"], json!(false));
    h.run("report", json!({"page": one.hex(), "group": {"field": "potential", "new_sheet": true}})).unwrap();
    assert_eq!(shows(&mut h, one), own);
    assert_eq!(h.doc().reports()[&own].place, Place::Project);
    // One undo for each change; the first gives the page its ready-made list back.
    h.run("undo", json!({})).unwrap();
    h.run("undo", json!({})).unwrap();
    assert!(shows(&mut h, one) == WIRE_LIST && h.doc().reports().is_empty());
    h.run("redo", json!({})).unwrap();
    assert_eq!(shows(&mut h, one), own);
    // A drawn page has no such choices.
    let drawn = page(&mut h, json!({"title": "Drawn"}));
    assert!(h.run("report", json!({"page": drawn.hex(), "no_group": true})).is_err());
}
