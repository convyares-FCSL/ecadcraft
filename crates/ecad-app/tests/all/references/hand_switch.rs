//! On the demo: from a contact block of a switch worked by hand to its first block, as from a contact to its coil, and
//! between the main symbols of a device drawn more than once.

use ecad_app::inspector;
use ecad_electrical::devices::hover::with_device_references;
use ecad_model::{DeviceId, PageId, RepresentationId, Subject};
use serde_json::{Value, json};

use crate::checks::miswired::Drawn;
use crate::common::ById;
use crate::pages::project_panel::doc;

fn rep(v: &Value) -> RepresentationId {
    serde_json::from_value(v["representation"].clone()).unwrap()
}

fn device(d: &mut Drawn, tag: &str) -> DeviceId {
    doc(&mut d.h).components_tagged(tag)[0]
}

/// The page and symbol `refgoto` opens from `source`.
fn goto(d: &mut Drawn, source: RepresentationId) -> (PageId, RepresentationId) {
    let v = d.run("refgoto", json!({"source": source.hex()}));
    (serde_json::from_value(v["page"].clone()).unwrap(), serde_json::from_value(v["target"].clone()).unwrap())
}

fn hover(d: &mut Drawn, c: DeviceId, r: RepresentationId) -> String {
    let m = doc(&mut d.h);
    with_device_references(&m, c, r, vec!["id".into()]).iter().map(|l| format!("{l:?}")).collect()
}

#[test]
fn a_hand_switchs_block_goes_to_its_first_block() {
    let mut d = Drawn::new("hand-switch");
    let s01 = device(&mut d, "-S01");
    // The button itself is on Control; the block that tells the PLC is on a page after it.
    let (lead, home) = {
        let m = doc(&mut d.h);
        let on_control = |r: &ecad_model::Representation| r.form == ecad_model::Form::Symbol && m.pages()[&r.page].title == "Control";
        m.representations_of(Subject::Device(s01)).find(|(_, r)| on_control(r)).map(|(i, r)| (i, r.page)).unwrap()
    };
    let block = rep(&d.place("pbno", "S01", [100.0, 200.0]));
    assert_eq!(goto(&mut d, block), (home, lead));
    let said = hover(&mut d, s01, block);
    assert!(said.contains("First block") && !said.contains("not drawn"), "{said}");
    assert!(!hover(&mut d, s01, lead).contains("not drawn"), "a hand switch has no coil to be missing");
    // By hand: the block selected, Where it is drawn lists both, and the first block's row opens it.
    d.h.state_mut().goto_symbol(block).unwrap();
    d.h.set_size(eframe::egui::vec2(1920.0, 1600.0));
    crate::inspector::tabs::only(&mut d.h, ecad_app::shell::cards::Card::Device);
    let rows = d.h.state().settings.inspector.device.clone().expect("a device selected").drawn;
    let i = rows.iter().position(|r| r.rep == Some(lead)).unwrap_or_else(|| panic!("the first block is listed: {rows:?}"));
    assert!(rows[i].what.contains("first block") && rows.iter().any(|r| r.this && r.rep == Some(block)), "{rows:?}");
    if d.h.query_by_id(&format!("{}.{i}", inspector::DRAWN_ROW)).is_none() {
        d.h.get_by_id(&inspector::section_name("drawn")).click();
        d.h.run_steps(3);
    }
    d.h.get_by_id(&format!("{}.{i}", inspector::DRAWN_ROW)).click();
    d.h.run_steps(8);
    assert_eq!(d.h.state().panel.active, Some(home));
    assert_eq!(d.h.state().settings.inspector.device.as_ref().and_then(|x| x.rep), Some(lead), "selected there");
    // A block on the first block's own page goes to it too.
    let beside = rep(&d.place("pbno", "S01", [300.0, 100.0]));
    assert_eq!(goto(&mut d, beside), (home, lead));
}

#[test]
fn a_second_main_symbol_says_where_else_its_device_is_drawn_and_goes_there() {
    let mut d = Drawn::new("second-main");
    let h01 = device(&mut d, "-H01");
    let main = ecad_electrical::symbols::reps::head(&doc(&mut d.h), h01).unwrap();
    let home = doc(&mut d.h).representations()[&main].page;
    let here = d.h.state().panel.active.unwrap();
    let second = rep(&d.place("lamp", "H01", [100.0, 200.0]));
    let number = |d: &mut Drawn, p| ecad_electrical::references::cables::page_number(&doc(&mut d.h), p);
    for (from, to, page) in [(second, main, home), (main, second, here)] {
        let said = hover(&mut d, h01, from);
        let at = format!("Also drawn on: {}/", number(&mut d, page));
        assert!(said.contains(&at), "{at} in {said}");
        assert_eq!(goto(&mut d, from), (page, to));
    }
}
