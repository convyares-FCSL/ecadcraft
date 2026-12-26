//! A panel layout page names its devices by their tags (docs/user/panel-layout.md): a manufacturer part number is on the
//! BOM, never on the panel, however much room its device has.

use crate::canvas::mouse::doc;
use crate::shell::on_the_demo::demo;
use ecad_canvas::doc::EntityKind;
use ecad_model::PageKind;
use serde_json::json;

#[test]
fn a_panel_layout_page_writes_no_part_number() {
    let (_tmp, mut h, _) = demo("panel-no-numbers");
    h.state_mut().cad.run("partset", json!({"device": "-Q01", "manufacturer": "Generic", "manufacturer_part_no": "ISO-3"})).unwrap();
    let d = doc(&mut h);
    let numbers: Vec<String> = d.devices().values().filter_map(|x| x.manufacturer_part_no().map(ToString::to_string)).collect();
    assert!(numbers.iter().any(|n| n == "ISO-3"), "{numbers:?}");
    let styles = ecad_engine::styles::draw::DrawStyles::new(&d, &ecad_model::palette::sheet::PAPER);
    let mut tags = 0;
    for page in d.page_order().iter().filter(|p| matches!(d.pages()[p].kind, PageKind::PanelLayout { .. })) {
        for part in ecad_engine::panel::draw::parts_on_page(&d, *page, &styles, &Default::default(), None) {
            let EntityKind::Text(t) = &part.kind else { continue };
            tags += usize::from(t.value == "-Q01");
            assert!(!numbers.contains(&t.value), "{} is on the panel page", t.value);
        }
    }
    assert!(tags > 0, "-Q01 is named by its tag");
}
