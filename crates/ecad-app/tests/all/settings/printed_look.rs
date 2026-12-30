//! What a page prints by default (each topic of Settings, its Defaults) on the demo project with a page of every kind:
//! the built-in sizes print what they always did, each one changed changes a page, and Reset brings the page back.

use std::collections::{BTreeMap, BTreeSet};

use ecad_app::settings::{Section, topic};
use ecad_canvas::doc::Drawing;
use ecad_electrical::reports::kept::ReportModels;
use ecad_engine::HandleMap;
use ecad_model::{CableId, Document, PageId};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{Deltas, doc, shot};
use crate::common::ById;
use crate::plc::counts_on_the_demo::{H, run};
use crate::settings::drawing_language::every_kind;

/// Each default of a printed look, its topic, the built-in value and another one.
const LOOKS: &[(&str, Section, &str, &str)] = &[
    ("front.cover.line_height", Section::Sheet, "7", "10"),
    ("front.cover.block_gap", Section::Sheet, "8", "12.5"),
    ("front.cover.symbol_width", Section::Sheet, "18", "7.5"),
    ("front.cover.symbol_height", Section::Sheet, "13", "5"),
    ("front.cover.logo_width", Section::Sheet, "65", "40"),
    ("front.cover.block_title", Section::Sheet, "0.5", "0.6"),
    ("front.cover.body", Section::Sheet, "0.35", "0.3"),
    ("front.cover.column_head", Section::Sheet, "0.24", "0.3"),
    ("front.cover.customer", Section::Sheet, "0.38", "0.5"),
    ("page.title_block.top_row", Section::Sheet, "15", "17.5"),
    ("page.title_block.middle_row", Section::Sheet, "12.5", "10"),
    ("page.title_block.page_column", Section::Sheet, "30", "40"),
    ("page.title_block.drawing_column", Section::Sheet, "90", "100"),
    ("page.title_block.project_column", Section::Sheet, "80", "100"),
    ("page.title_block.rev_box", Section::Sheet, "25", "30"),
    ("page.title_block.revision_rows", Section::Sheet, "7", "5"),
    ("page.report.row_height", Section::Sheet, "5", "7.5"),
    ("page.report.header_height", Section::Sheet, "7", "10"),
    ("page.report.line_weight", Section::Sheet, "0.25", "0.35"),
    ("strippage.jumper_bar_gap", Section::Terminals, "2", "2.5"),
    ("strippage.cable_gap", Section::Terminals, "2.5", "5"),
    ("strippage.cable_box_width", Section::Terminals, "8", "10"),
    ("strippage.cable_box_height", Section::Terminals, "24", "30"),
    ("wiring.cable_weight", Section::Wires, "0.7", "0.5"),
    ("wiring.cable_line", Section::Wires, "dashed", "continuous"),
    ("wiring.busbar_weight", Section::Wires, "0.7", "1"),
    ("wiring.junction_dot", Section::Wires, "1", "1.5"),
];

/// The demo has no logo, and no second jumper bar or cable at a strip: these change nothing there.
const NOT_IN_THE_DEMO: &[&str] = &["front.cover.logo_width", "strippage.jumper_bar_gap", "strippage.cable_gap"];

/// What each page draws, every cable as its fan: every entity but for its handle, on every sheet of a generated page.
fn drawn(d: &Document) -> BTreeMap<PageId, Vec<String>> {
    let reports = ReportModels::build_with(d, &ecad_engine::styles::draw::LOOK);
    let (base, none, paper) = (Drawing::default(), HandleMap::default(), &ecad_model::palette::sheet::PAPER);
    let fans: BTreeSet<CableId> = d.cables().keys().copied().collect();
    let page = |p: &PageId| {
        let (drawing, _) = ecad_engine::project::project_page_with(d, *p, &base, &none, &fans, 0.01, Some(&reports), paper).unwrap();
        (*p, drawing.model.iter().map(|e| format!("{:?} {:?}", e.common, e.kind)).collect())
    };
    d.page_order().iter().map(page).collect()
}

fn set(h: &mut H, key: &str, value: Option<&str>) {
    let p = value.map_or_else(|| json!({"key": key, "reset": true}), |v| json!({"key": key, "value": v}));
    run(h, "setdefault", p).unwrap_or_else(|e| panic!("{key} {value:?}: {e}"));
}

fn project(deltas: &Deltas) -> (tempfile::TempDir, H) {
    let (tmp, mut h) = every_kind(deltas);
    let d = doc(&mut h);
    // The wire to the contactor's coil has a line of its own. One that shares its line with others can have none that shows how it
    // looks: a line looks as the one wire it stands for.
    let ends = |w: &ecad_model::Wire| w.ends.map(|t| ecad_electrical::wires::words::point_words(&d, t));
    let to_coil = |w: &ecad_model::Wire| ["-F11:12", "-K01:A1"].iter().all(|t| ends(w).iter().any(|end| end == t));
    let wire = d.wires().iter().find(|(_, w)| to_coil(w)).expect("the wire to the coil").0.hex();
    run(&mut h, "busbar", json!({"wires": [wire]})).unwrap();
    run(&mut h, "projectprops", json!({"customer": "Northfield"})).unwrap();
    (tmp, h)
}

#[test]
fn the_built_in_look_prints_as_it_did_and_each_default_changes_its_page() {
    let (_tmp, mut h) = project(&Deltas::default());
    let plain = drawn(&doc(&mut h));
    // The sizes the pages have always had, written out: the same drawing.
    for (key, _, built_in, _) in LOOKS {
        set(&mut h, key, Some(built_in));
    }
    assert!(drawn(&doc(&mut h)) == plain, "a built-in value is not what the page printed");
    for (key, _, _, _) in LOOKS {
        set(&mut h, key, None);
    }
    let mut same = Vec::new();
    for (key, _, _, other) in LOOKS {
        set(&mut h, key, Some(other));
        if drawn(&doc(&mut h)) == plain {
            same.push(*key);
        }
        set(&mut h, key, None);
    }
    assert_eq!(same, NOT_IN_THE_DEMO, "no page changed");
    assert!(drawn(&doc(&mut h)) == plain, "Reset brings every page back");
}

fn picture(h: &mut H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        h.run_steps(3);
        shot(h, deltas, &std::path::Path::new(&dir).join(name));
    }
}

/// Prints the project when pictures are asked for.
fn print(h: &mut H, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        run(h, "printbook", json!({"path": std::path::Path::new(&dir).join(name)})).unwrap();
    }
}

fn type_in(h: &mut H, key: &str, text: &str) {
    let id = format!("{}.{key}", topic::VALUE);
    h.get_by_id(&id).focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_id(&id).type_text(text);
    h.run_steps(2);
    h.get_by_id(&format!("{}.{key}", topic::APPLY)).click();
    h.run_steps(4);
}

#[test]
fn a_look_is_set_in_settings_and_refused_with_its_range() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = project(&deltas);
    h.set_size(egui::vec2(1920.0, 1080.0));
    for (key, section, ..) in LOOKS {
        assert!(topic::entries(*section).any(|e| e.key == *key), "{key} is on {section:?}");
    }
    print(&mut h, "before.pdf");
    for (section, key, name) in [
        (Section::Sheet, "front.cover.line_height", "settings-cover.png"),
        (Section::Sheet, "page.report.line_weight", "settings-title-block-and-tables.png"),
        (Section::Terminals, "strippage.cable_box_height", "settings-terminals.png"),
        (Section::Wires, "wiring.junction_dot", "settings-wires.png"),
    ] {
        h.state_mut().open_settings(section);
        h.run_steps(4);
        h.get_by_id(&format!("{}.{key}", topic::VALUE)).scroll_to_me();
        h.run_steps(4);
        picture(&mut h, &deltas, name);
    }
    h.state_mut().open_settings(Section::Sheet);
    h.run_steps(4);
    let before = doc(&mut h);
    type_in(&mut h, "page.title_block.top_row", "30 mm");
    assert!(h.query_by_label_contains("from 12.5 mm to 17.5 mm").is_some(), "the range is said");
    assert!(doc(&mut h) == before, "a refused size changes nothing");
    picture(&mut h, &deltas, "settings-refused.png");
    // With its unit, without one, and with a comma.
    let entry = ecad_drawing_style::REGISTRY.entries().find(|e| e.key == "page.title_block.top_row").unwrap();
    for (typed, mm) in [("17.5 mm", 17.5), ("12.5", 12.5), ("17,5", 17.5), ("0.6 in", 15.24)] {
        type_in(&mut h, entry.key, typed);
        let d = doc(&mut h);
        let r = ecad_model::registry::resolve(&d, entry, ecad_model::registry::Scope::project());
        assert_eq!((r.number(), r.from), (mm, ecad_model::registry::Source::Project), "{typed}");
    }
    for (key, value) in [("page.title_block.top_row", "17.5"), ("page.title_block.project_column", "100"), ("page.report.row_height", "7.5")] {
        set(&mut h, key, Some(value));
    }
    for (key, value) in [("front.cover.line_height", "10"), ("strippage.cable_box_height", "30"), ("strippage.cable_box_width", "12.5")] {
        set(&mut h, key, Some(value));
    }
    print(&mut h, "after.pdf");
    picture(&mut h, &deltas, "settings-changed.png");
}
