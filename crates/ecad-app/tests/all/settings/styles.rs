//! In the app, headless (egui_kittest): the standard header makes
//! a standard after saying nothing is written until Enter; the catalogue strip shows the text,
//! location and frame tables; a style's detail says the consequence first and applies a field in
//! one transaction, patching one row (no rebuild); the inspector's Style row lists the text styles
//! and chooses one for the device; the status bar names the standard.
//!
//! The update map's counters (`rebuilds` / `patches`) in the app, headless (egui_kittest):
//! a `style` change patches the
//! Standards tables and rebuilds none; a commit that touches no style or registry key leaves them
//! alone; the catalogue strip names each catalogue.

use crate::canvas::mouse::{doc, harness_with, head, ok};
use crate::common::ById;
use ecad_app::settings::standards;
use ecad_app::settings::style_catalogues as sc;
use ecad_model::StyleRef;
use ecad_model::registry::Source;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ecad_app::shell::app::App>;

fn click(h: &mut H, label: &str) {
    crate::common::get_by_key(h, label).click();
    h.run_steps(3);
}

fn fixture() -> H {
    let mut h = harness_with(None);
    ok(&mut h, r#"place {"symbol":"coil","at":[100,100]}"#);
    h
}

#[test]
fn the_header_makes_a_standard_and_the_status_bar_names_it() {
    let mut h = fixture();
    h.state_mut().open_standard(None);
    h.run_steps(3);
    assert!(h.query_by_id(standards::HEADER).is_some());
    click(&mut h, standards::MAKE);
    assert!(h.query_by_id(standards::HEADER_NAME).is_some(), "an inline name field, no dialog");
    let before = head(&mut h);
    h.state_mut().settings.standards.header = standards::HeaderMode::Make("House".into());
    h.run_steps(2);
    assert_eq!(head(&mut h), before, "nothing written while typing");
    click(&mut h, standards::HEADER_CONFIRM);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(doc(&mut h).company_library().map(|(_, l)| l.name.to_string()).as_deref(), Some("House"));
    assert_eq!(h.state_mut().standard_words(), "Standard: House");
    assert!(h.query_by_id(standards::BACK).is_some() && h.query_by_id(standards::RENAME).is_some());
    // Back to the picked standard says its consequence first, then goes on the confirm.
    click(&mut h, standards::BACK);
    assert!(h.query_by_id(standards::HEADER_CONSEQUENCE).is_some());
    assert_eq!(head(&mut h), before + 1, "said, not applied");
    click(&mut h, standards::HEADER_CONFIRM);
    assert!(doc(&mut h).company().is_none());
}

#[test]
fn a_style_field_applies_in_one_transaction_and_patches_one_row() {
    let mut h = fixture();
    for (word, _) in standards::CATALOGUES {
        h.state_mut().open_catalogue(*word);
        h.run_steps(4);
        let v = &h.state().settings.standards;
        assert_eq!(v.cats[v.catalogue].0.catalogue.catalogue, *word, "it opens on its page");
    }
    h.state_mut().open_catalogue(ecad_model::StyleCatalogue::Text);
    h.run_steps(4);
    let v = &h.state().settings.standards;
    assert_eq!(v.catalogue, 0);
    let (text, _) = &v.cats[0];
    let tag = text.key_of(&StyleRef::Builtin("tag".into())).unwrap();
    let rows = ecad_widgets::table::TableSource::keys(text).len();
    assert_eq!(rows, ecad_model::look::TextKind::ALL.len(), "one row per text style");
    h.state_mut().settings.standards.style_focus = Some(tag);
    h.run_steps(3);
    assert!(h.query_by_id("ecad.standards.style.field.colour").is_some());
    let (rebuilds, patches) = (h.state().settings.standards.rebuilds, h.state().settings.standards.patches);
    // Typing a colour says the consequence first; it is written when the box is left, one transaction.
    let before = head(&mut h);
    let colour = "ecad.standards.style.field.colour";
    h.get_by_id(colour).focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_id(colour).type_text("RD");
    h.run_steps(2);
    assert!(h.query_by_id(sc::CONSEQUENCE).is_some(), "the consequence line comes first");
    assert_eq!(head(&mut h), before);
    assert_eq!(crate::common::focused(&h).as_deref(), Some(colour), "the box keeps the keyboard");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let err = h.state().settings.standards.style_detail.error.clone();
    assert_eq!(head(&mut h), before + 1, "one transaction ({err:?})");
    let v = &h.state().settings.standards;
    assert_eq!((v.rebuilds, v.patches), (rebuilds, patches + 1), "patched, not rebuilt");
    let row = v.cats[0].0.row(tag).unwrap();
    assert!(row.overridden, "the badge's dot");
    assert!(row.values.iter().any(|(val, from)| val == "RD" && *from == Source::Project), "{:?}", row.values);
    // A commit touching no style or default leaves every table alone.
    ok(&mut h, r#"wire {"points":[[0,150],[40,150]]}"#);
    h.run_steps(2);
    let v = &h.state().settings.standards;
    assert_eq!((v.rebuilds, v.patches), (rebuilds, patches + 1));
}

#[test]
fn the_inspector_chooses_a_text_style_for_the_device() {
    let mut h = fixture();
    ok(&mut h, r#"setstyle {"catalogue":"text","new":true,"name":"Tag large","fields":{"height":5}}"#);
    let d = doc(&mut h);
    let rep = *d.representations().keys().next().unwrap();
    let c = *d.devices().keys().next().unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(3);
    let rows = &h.state().settings.inspector.rows;
    let style = rows.iter().find(|r| r.key == "text.tag.style").expect("a Tag style row").clone();
    assert!(style.styles.iter().any(|(_, n)| n == "Tag large"), "{:?}", style.styles);
    assert_eq!(style.value, "Tag");
    // The size list is on the Layout tab, under Text on the sheet.
    h.state_mut().open_inspector();
    h.run_steps(3);
    assert!(h.query_by_id("ecad.inspector.style.text.tag.style").is_some());
    let large = style.styles.iter().find(|(_, n)| n == "Tag large").unwrap().0.clone();
    let line = ecad_app::inspector::setdefault_line(
        "text.tag.style",
        ecad_model::registry::Level::Object,
        ecad_electrical::styles::commands::defaults::Target::Device(c),
        Some(&large),
    );
    h.state_mut().inspector_action(ecad_app::inspector::InspectorAction::Run("text.tag.style", line));
    h.run_steps(3);
    assert_eq!(doc(&mut h).devices()[&c].properties.get("text.tag.style"), Some(&large));
    let rows = &h.state().settings.inspector.rows;
    let style = rows.iter().find(|r| r.key == "text.tag.style").unwrap();
    assert_eq!((style.value.as_str(), style.from), ("Tag large", Source::Object));
    assert!(h.query_by_id("ecad.inspector.reset.text.tag.style").is_some(), "Reset clears it");
}

/// Screenshots for a person to look at (written when `ECAD_TESTER_SHOTS` names a folder and a
/// wgpu adapter exists; never committed): Settings ▸ Standard on the text and wire catalogues
/// with a style's detail, a 24 V wire's Wire type row in the inspector, and one page printed mono
/// and in colour (PDF, beside the PNGs).
#[test]
#[ignore = "slow: a 1920×1080 app and two prints; run by name for the screenshots"]
fn look_check_screenshots() {
    use std::sync::Arc;
    let deltas: crate::canvas::mouse::Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    ok(&mut h, r#"place {"symbol":"coil","at":[100,100]}"#);
    for (y, pot) in [(150.0, "L1"), (140.0, "N"), (130.0, "PE"), (120.0, "24V"), (110.0, "0V")] {
        landed_wire(&mut h, y, pot);
    }
    ok(&mut h, r#"standard {"new":"House"}"#);
    ok(&mut h, r#"setstyle {"catalogue":"text","id":"tag","fields":{"colour":"RD"}}"#);
    let out = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from);
    let save = |h: &H, name: &str| {
        if let Some(dir) = &out
            && std::fs::create_dir_all(dir).is_ok()
            && crate::canvas::mouse::shot(h, &deltas, &dir.join(name)).is_none()
        {
            eprintln!("no wgpu adapter: {name} skipped");
        }
    };

    // Settings ▸ Text and tags: the text styles with Tag's detail, then the wire types.
    h.state_mut().open_catalogue(ecad_model::StyleCatalogue::Text);
    h.run_steps(4);
    let tag = h.state().settings.standards.cats[0].0.key_of(&StyleRef::Builtin("tag".into())).unwrap();
    h.state_mut().settings.standards.style_focus = Some(tag);
    h.run_steps(4);
    save(&h, "050-standards-text.png");
    // Wire types stand in Wiring.
    h.state_mut().open_catalogue(ecad_model::StyleCatalogue::Wire);
    assert!(h.state().wire_types_shown() && !h.state().shell.settings_open);
    h.run_steps(4);
    save(&h, "050-wire-types.png");
    h.state_mut().close_settings();
    h.run_steps(3);

    // The 24 V wire selected: the inspector's Wire type row says where its wire type comes from.
    assert_wire_type_from_potential(&mut h, "24V", "Panel wire");
    save(&h, "050-inspector-wire-type.png");

    // One page printed mono and in colour.
    if let Some(dir) = &out {
        for (word, file) in [("mono", "050-print-mono.pdf"), ("colour", "050-print-colour.pdf")] {
            let path = dir.join(file).to_string_lossy().into_owned();
            let r = h.state_mut().cad.session.execute("printbook", &serde_json::json!({"scope": {"pages": "1"}, "path": path, "colour": word}));
            if let Err(e) = r {
                eprintln!("printbook {word}: {e}");
            }
        }
    }
}

/// A wire at height `y` with potential `pot`, its line landed on a terminal block at each end (a
/// line with a free end carries no wire); the blocks' points are read from the drawing.
fn landed_wire(h: &mut H, y: f64, pot: &str) {
    let mut ends = Vec::new();
    for x in [40.0, 160.0] {
        let v = h.state_mut().cad.session.execute("place", &serde_json::json!({"symbol": "terminal_block", "at": [x, y]})).unwrap();
        let rep = ecad_model::RepresentationId::parse(v["representation"].as_str().unwrap()).unwrap();
        let d = doc(h);
        let page = d.page_order()[0];
        let at = ecad_model::connectivity::derive::connection_point_positions(&d, page).into_iter().filter(|(_, r, _)| *r == rep).map(|(_, _, p)| p);
        // The left block's rightmost point and the right block's leftmost.
        let pick = at.reduce(|a, b| if (b.x > a.x) == (x < 100.0) { b } else { a }).unwrap();
        ends.push(pick);
    }
    let (a, b) = (ends[0], ends[1]);
    let mid = (a.x + b.x) / 2.0;
    let points =
        if a.y == b.y { serde_json::json!([[a.x, a.y], [b.x, b.y]]) } else { serde_json::json!([[a.x, a.y], [mid, a.y], [mid, b.y], [b.x, b.y]]) };
    h.state_mut().cad.session.execute("wire", &serde_json::json!({"points": points, "potential": pot})).unwrap();
    h.run_steps(1);
}

/// Select the line of the wire of potential `pot` on the first page: the inspector's Wire type row
/// names `wiretype` and says it comes from the potential.
fn assert_wire_type_from_potential(h: &mut H, pot: &str, wire_type: &str) {
    let handle = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            let page = doc.page_order()[0];
            let conn = doc.connectivity();
            let potential = |c| {
                let net = conn.net(conn.net_of_conductor(c)?)?;
                ecad_model::connectivity::wiring::net_potential(doc, net).name
            };
            let w = doc.wires().keys().copied().find(|c| potential(*c).as_deref() == Some(pot)).unwrap();
            let (item, _) = ecad_model::connectivity::derive::route_on_page(doc, w, page).unwrap();
            p.pages[&page].map.item(item).unwrap()
        })
        .unwrap()
    };
    h.state_mut().cad.session.set_selection(vec![handle]);
    h.run_steps(4);
    let rows = &h.state().settings.inspector.rows;
    let cat = rows
        .iter()
        .find(|r| r.key == "wire.type")
        .unwrap_or_else(|| panic!("a Wire type row in {:?}", rows.iter().map(|r| &r.key).collect::<Vec<_>>()));
    assert!(cat.value.contains(wire_type) && cat.value.contains("(from "), "{}", cat.value);
}

/// A selected line shows the wire it carries in the inspector (its wire type, and where that
/// comes from).
#[test]
fn a_selected_line_shows_its_wire_in_the_inspector() {
    let mut h = harness_with(None);
    landed_wire(&mut h, 120.0, "24V");
    assert_wire_type_from_potential(&mut h, "24V", "Panel wire");
}

fn counters(h: &H) -> (u64, u64) {
    let v = &h.state().settings.standards;
    (v.rebuilds, v.patches)
}

fn shown_standards() -> H {
    let mut h = harness_with(None);
    ok(&mut h, r#"place {"symbol":"coil","at":[100,100]}"#);
    // A wire runs between two connection points.
    crate::common::points_at(h.state_mut(), &[(0.0, 50.0), (60.0, 50.0)]);
    ok(&mut h, r#"wire {"points":[[0,50],[60,50]],"potential":"24V"}"#);
    h.state_mut().open_standard(None);
    h.run_steps(3);
    h
}

/// `style` on `tag` patches (`patches +1`, `rebuilds +0`); an unrelated commit touches
/// nothing; a standard value and `SetStandard` patch, never rebuild.
#[test]
fn style_changes_patch_the_standards_tables_and_rebuild_none() {
    let mut h = shown_standards();
    let (rebuilds, patches) = counters(&h);
    assert_eq!(rebuilds, 1, "built on first show");
    ok(&mut h, r#"wire {"points":[[0,150],[40,150]]}"#);
    h.run_steps(2);
    assert_eq!(counters(&h), (rebuilds, patches), "a commit touching no style or key leaves the tables alone");
    ok(&mut h, r#"setstyle {"catalogue":"text","id":"tag","fields":{"height":3}}"#);
    h.run_steps(2);
    assert_eq!(counters(&h), (rebuilds, patches + 1), "one patch");
    ok(&mut h, r#"standard {"new":"House"}"#);
    h.run_steps(2);
    ok(&mut h, r#"setdefault {"key":"symbol.coil.prefix","level":"standard","value":"Q"}"#);
    h.run_steps(2);
    let (r, _) = counters(&h);
    assert_eq!(r, rebuilds, "no rebuild for a standard or a standard value");
    ok(&mut h, "u");
    h.run_steps(2);
    assert_eq!(counters(&h).0, rebuilds, "undo patches too");
}

/// A wire type change patches, rebuilds nothing.
#[test]
fn a_change_of_a_type_patches_and_rebuilds_none() {
    let mut h = shown_standards();
    let (rebuilds, patches) = counters(&h);
    ok(&mut h, r#"setstyle {"catalogue":"text","id":"tag","fields":{"height":"3"}}"#);
    h.run_steps(2);
    assert_eq!(counters(&h), (rebuilds, patches + 1));
    let c = crate::canvas::mouse::doc(&mut h).wires().keys().next().copied().unwrap();
    ok(&mut h, r#"setstyle {"catalogue":"wire","new":true,"name":"signal"}"#);
    let rebuilds = counters(&h).0;
    ok(&mut h, &format!(r#"wiretype {{"wire":"{}","value":"signal"}}"#, c.hex()));
    h.run_steps(2);
    assert_eq!(counters(&h).0, rebuilds);
}

/// Every table of styles and types opens from a line named after it on its page, or has a tab with its name; the standard header
/// and its Make button are named.
#[test]
fn the_tables_of_styles_and_the_header_are_named() {
    let mut h = shown_standards();
    assert!(h.query_by_id("ecad.standards.header").is_some(), "header");
    assert!(h.query_by_id("ecad.standards.header.make").is_some(), "Make a standard");
    for (word, _) in standards::CATALOGUES {
        h.state_mut().open_catalogue(*word);
        h.run_steps(4);
        let id = ecad_app::settings::page::opens_id(ecad_app::settings::lines::Own::Catalogue(*word));
        let line = ecad_app::settings::lines::catalogue(*word).unwrap();
        let tab = line.tab.filter(|tab| ecad_app::text::by_id(tab) == line.name()).map(|tab| format!("{}.{tab}", ecad_app::settings::page::TAB));
        let shown = tab.map_or_else(
            || h.query_by_id(&id),
            |tab| h.query_by_id(&tab).filter(|n| n.accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)),
        );
        assert!(shown.is_some(), "{id}");
    }
}

/// The line on Wires and cables that leads to Wiring ▸ Wire types.
#[test]
fn a_line_leads_to_the_wire_types() {
    let mut h = shown_standards();
    let line = ecad_app::settings::lines::LINES.iter().find(|l| l.own == Some(ecad_app::settings::lines::Own::Wiring)).unwrap();
    h.state_mut().open_line(line, None);
    h.run_steps(10);
    egui_kittest::kittest::Queryable::get_by_label(&h, "Wire types").click();
    h.run_steps(4);
    assert!(h.state().wire_types_shown() && !h.state().shell.settings_open);
}
