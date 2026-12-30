//! A cable said in one `cableslash`, and the line a cable is drawn with (docs/user/cables.md, "Make a cable with a slash").

use crate::common::{H, id, pts};
use ecad_canvas::doc::Entity;
use ecad_engine::export::pdf;
use ecad_engine::export::printbook;
use ecad_model::{CableId, ItemId, PageId, palette::line};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::rc::Rc;

fn four_wires(seed: u64) -> (H, PageId) {
    let mut h = H::new(seed);
    let page = h.first_page();
    for y in [100.0, 105.0, 110.0, 115.0] {
        let run = [(40.0, y), (160.0, y)];
        h.points_at(&run);
        h.run("wire", json!({"points": pts(&run)})).unwrap();
    }
    (h, page)
}

fn slash(h: &mut H, more: Value) -> Result<Value, String> {
    let mut v = json!({"from": [100, 95], "to": [104, 120]});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    h.run("cableslash", v)
}

#[test]
fn one_call_makes_a_cable_with_its_type_length_and_cores() {
    let (mut h, _) = four_wires(0x98_01);
    let before = h.head();
    let r = slash(&mut h, json!({"tag": "-W5", "cable_type": "H07RN-F 5G1.5", "length": 12.5, "cores": ["2", "1", "4", "GNYE"]})).unwrap();
    assert_eq!(h.head(), before + 1, "one step");
    let k: CableId = id(&r, "cable");
    let d = h.doc();
    let c = &d.cables()[&k];
    assert_eq!(c.tag(), Some("-W05"));
    assert_eq!(
        c.cable_type.as_ref().map(|t| ecad_model::registry::styles::name(&d, &ecad_electrical::styles::cable::CATALOGUE, t)).as_deref(),
        Some("H07RN-F 5G1.5")
    );
    assert_eq!(ecad_electrical::cables::read(&d, k, ecad_electrical::cables::CableField::Length).as_deref(), Some("12.5"));
    let on: Vec<&str> = c.cores.iter().filter(|m| m.route().is_some() || m.wire().is_some()).filter_map(|m| m.label_str()).collect();
    assert_eq!((c.cores.len(), on.len()), (5, 4), "one core is spare: {on:?}");
    h.run("u", json!({})).unwrap();
    assert!(h.doc().cables().is_empty());
}

#[test]
fn what_cannot_be_is_refused_in_words_and_writes_nothing() {
    let (mut h, _) = four_wires(0x98_02);
    let before = h.head();
    for (more, says) in [
        (json!({"cable_type": "H07RN-F 3G1.5"}), "has 3 cores; the line crosses 4 wires"),
        (json!({"cable_type": "H07RN-F 4G1.5", "cores": ["1", "2"]}), "names 2 cores; the line crosses 4 wires"),
        (json!({"cores": ["1", "2", "2", "3"]}), "names core 2 twice"),
        (json!({"cable_type": "H07RN-F 4G1.5", "cores": ["1", "2", "3", "9"]}), "has no core 9"),
        (json!({"length": "long"}), "Length must be a number of metres"),
    ] {
        let e = slash(&mut h, more.clone()).unwrap_err();
        assert!(e.contains(says), "{more}: {e}");
        assert_eq!(h.head(), before, "{more}");
    }
    let k: CableId = id(&slash(&mut h, json!({})).unwrap(), "cable");
    let e = h.run("cableslash", json!({"from": [60, 95], "to": [64, 120], "cable": k.hex(), "length": 3})).unwrap_err();
    assert!(e.contains("cableedit"), "{e}");
}

/// The strokes of a page of the book: each dash of a line is one.
pub(crate) fn strokes(h: &mut H, page: PageId) -> usize {
    let tol = h.p(|p| p.tolerance);
    let (d, sheets) = printbook::build(&h.doc(), &[page], &BTreeSet::new(), tol, None).unwrap();
    let drawn = Rc::new(pdf::Drawn::new(d, sheets.clone()));
    let look = pdf::Look { mono: true, lineweights: true, grey_pictures: false, compress: false };
    let bytes = pdf::write(&sheets, look, &mut |_, _| Ok(Rc::clone(&drawn))).unwrap();
    String::from_utf8_lossy(&bytes).split_ascii_whitespace().filter(|w| *w == "l").count()
}

#[test]
fn the_line_of_a_cable_is_dashed_by_the_projects_setting() {
    let (mut h, page) = four_wires(0x98_03);
    let r = slash(&mut h, json!({"tag": "-W5"})).unwrap();
    let (k, item): (CableId, ItemId) = (id(&r, "cable"), id(&r, "item"));
    let of = |h: &mut H| -> Entity {
        let slash = h.handle_of(page, item);
        Entity::clone(h.s.doc().unwrap().model.iter().find(|e| e.handle == slash).unwrap())
    };
    assert_eq!(of(&mut h).common.linetype, line::DASHED);
    let in_dashes = strokes(&mut h, page);
    let in_dxf = |h: &mut H| {
        let (_, files) = crate::export::dxf::export(h, json!({}));
        files.iter().flat_map(|(_, _, d)| d.model.iter().map(|e| e.common.linetype.clone()).collect::<Vec<_>>()).any(|l| l == line::DASHED)
    };
    assert!(in_dxf(&mut h), "dashed in the DXF");
    // As a fan the trunk follows it; the cores are solid.
    h.run("cableview", json!({"cable": k.hex(), "view": "fan"})).unwrap();
    let weights: BTreeSet<String> =
        h.s.doc().unwrap().model.iter().filter(|e| e.common.linetype == line::DASHED).map(|e| format!("{:?}", e.common.lineweight)).collect();
    assert_eq!(weights.into_iter().collect::<Vec<_>>(), ["Mm100(70)"], "the trunk, in the cable's own weight, and no core");
    h.run("cableview", json!({"cable": k.hex(), "view": "traditional"})).unwrap();
    h.run("setdefault", json!({"key": "wiring.cable_line", "value": "continuous"})).unwrap();
    assert_ne!(of(&mut h).common.linetype, line::DASHED, "solid when the project says so");
    assert!(!in_dxf(&mut h));
    assert!(in_dashes > strokes(&mut h, page) + 5, "in dashes in the PDF, and one stroke when solid");
    h.check();
}
