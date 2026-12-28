//! The graphic terminal plan on the demo, as a printed plan reads: each sheet titled by its strip and which of the
//! strip's sheets it is, a cable core with no wire number printing its colour and far end (no missing mark), the cable
//! box naming the cable's tag, part number and description once each, and every far device under the arrow with its
//! tag, description and location.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use serde_json::json;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The texts of each sheet of graphic page `page`, by sheet.
fn sheets(h: &mut H, page: ecad_model::PageId) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for i in 0..8 {
        h.state_mut().show_page(page).unwrap();
        if !h.state_mut().show_sheet(page, i) && i > 0 {
            break;
        }
        h.run_steps(4);
        let d = h.state().cad.session.doc().unwrap();
        out.push(
            d.model
                .iter()
                .filter_map(|e| match &e.kind {
                    ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
                    _ => None,
                })
                .collect(),
        );
    }
    out
}

#[test]
fn the_graphic_plan_prints_cores_cable_box_far_devices_and_title_as_a_printed_plan() {
    let tmp = tempfile::Builder::new().prefix("ecad-plan-print-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    // -W01 is given a part number and a description; its cores land on -X02 and run on to -F11.
    let w01 = doc(&mut h).cables_tagged("-W01")[0];
    h.state_mut()
        .cad
        .run("cableedit", json!({"cable": w01.hex(), "set": {"manufacturer_part_no": "CAB-415", "description": "Pump power cable"}}))
        .unwrap();
    ok(&mut h, r#"newpage {"generated":"terminal_blocks","style":"graphic"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    let all = sheets(&mut h, page);
    let x02 = all.iter().find(|t| t.iter().any(|x| x.starts_with("-X02 Motor terminals"))).expect("a -X02 sheet");
    // The title: the strip's tag and description and its sheet count, not the page's own title.
    assert!(x02.iter().any(|t| t == "-X02 Motor terminals (1/1)"), "{x02:?}");
    assert!(all.iter().flatten().all(|t| !t.starts_with("Terminal strips")), "the page's own title gives way to the strip's");
    // The cores print their colours and far ends, and no missing mark for the number they do not carry.
    for t in ["BN", "BK", "GY", "-F11:2"] {
        assert!(x02.iter().any(|x| x == t), "{t}: {x02:?}");
    }
    assert!(!x02.iter().any(|x| x == "?"), "no missing mark on -X02's sheet: {x02:?}");
    // The cable box: tag, part number and description, the part number once.
    for t in ["-W01", "CAB-415", "Pump power cable"] {
        assert_eq!(x02.iter().filter(|x| *x == t).count(), 1, "{t} once: {x02:?}");
    }
    // Under the arrow: the far device's tag, description (fitted to the room left) and location, each on its own line;
    // the title block names the page's location too.
    assert!(x02.iter().any(|x| x == "-F11"), "{x02:?}");
    assert!(x02.iter().any(|x| x.starts_with("Pump ov")), "-F11's description: {x02:?}");
    assert!(x02.iter().filter(|x| x.starts_with("+CP1")).count() > 1, "-F11's location: {x02:?}");
}
