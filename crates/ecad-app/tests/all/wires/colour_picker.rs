//! The one picker of a wire's or a core's colour, everywhere such a colour is chosen, on the demo
//! (docs/user/wires.md, "Choosing a colour").

use ecad_app::settings::potentials;
use ecad_app::shell::ListsView;
use ecad_model::{CableId, StyleRef, WireId, Word as _};
use eframe::egui::{Key, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::rating::H;
use super::rewired::{pick_in_wires, selected};
use super::volt_drop::{demo, run};
use crate::canvas::mouse::{Deltas, doc, head, shot};
use crate::common::{ById, has_key};
use crate::pages::project_workspace::show;

const CARD: &str = "ecad.wire.card.colour";
const IN_PROPERTIES: &str = "ecad.props.wire.colours";
const IN_SETTINGS: &str = "ecad.standards.style.field";

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(4);
    h.get_by_id(id).click();
    h.run_steps(5);
}

/// The picker of `id` has the usual colours, green/yellow among them, and a mix of up to three.
fn is_the_picker(h: &H, id: &str) {
    for part in ["BK", "BN", "BU", "GN/YE", "1.WH", "2.BU", "3.RD", "own", "find"] {
        assert!(has_key(h, &format!("{id}.{part}")), "{id}.{part}");
    }
}

/// White, blue and red, made in the open picker of `id`.
fn mix(h: &mut H, id: &str) {
    for part in ["1.WH", "2.BU", "3.RD", "own"] {
        press(h, &format!("{id}.{part}"));
    }
}

fn drawn_wire(h: &mut H) -> WireId {
    let page = run(h, "newpage", json!({"title": "Colours"}))["page"].clone();
    run(h, "openpage", json!({"page": page}));
    for x in [60.0, 160.0] {
        run(h, "place", json!({"symbol": "terminal_block", "at": [x, 200.0]}));
    }
    let v = run(h, "wire", json!({"points": [[60.0, 200.0], [160.0, 200.0]], "potential": "24V"}));
    WireId::parse(v["wire"].as_str().unwrap()).unwrap()
}

fn colour(h: &mut H, w: WireId) -> Option<String> {
    doc(h).wires()[&w].colours.as_ref().map(ToString::to_string)
}

/// On the cards of Wire and Multi-wire the box is still typed in, and its chevron opens the picker.
#[test]
fn the_cards_of_the_wire_tools_have_it() {
    let (_t, mut h) = demo(Deltas::default());
    let h = &mut h;
    drawn_wire(h);
    for tool in ["wire", "multiwire"] {
        h.state_mut().cad.session.start(tool).unwrap();
        h.run_steps(4);
        press(h, &format!("{CARD}.choose"));
        is_the_picker(h, CARD);
        mix(h, CARD);
        assert!(!has_key(h, &format!("{CARD}.own")), "it closes");
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let (one, several) = p.configure(&mut t.cad.session, |p| (p.defaults.wire_by_hand.clone(), p.defaults.multi_given.by_hand.clone())).unwrap();
        let given = if tool == "wire" { one } else { several };
        assert_eq!(given.colours.map(|c| c.to_string()).as_deref(), Some("WH/BU/RD"), "{tool}");
        h.state_mut().cad.session.cancel();
        h.state_mut().cad.session.cancel();
        h.run_steps(3);
    }
}

/// In Properties and in the Wires list: a tile is one step, a mix too, and the blank choice gives it back to the potential.
#[test]
fn a_drawn_wire_has_it_in_properties_and_in_the_list() {
    let (_t, mut h) = demo(Deltas::default());
    let h = &mut h;
    let w = drawn_wire(h);
    selected(h, w);
    let before = head(h);
    press(h, &format!("{IN_PROPERTIES}.choose"));
    is_the_picker(h, IN_PROPERTIES);
    press(h, &format!("{IN_PROPERTIES}.GN/YE"));
    assert_eq!((head(h), colour(h, w).as_deref()), (before + 1, Some("GN/YE")));
    press(h, &format!("{IN_PROPERTIES}.choose"));
    mix(h, IN_PROPERTIES);
    assert_eq!((head(h), colour(h, w).as_deref()), (before + 2, Some("WH/BU/RD")));
    pick_in_wires(h, w, ecad_app::wires::list::COLOUR, "Take its potential's");
    assert_eq!(colour(h, w), None);
    pick_in_wires(h, w, ecad_app::wires::list::COLOUR, "Orange");
    assert_eq!(colour(h, w).as_deref(), Some("OG"));
}

/// A cable drawn on the demo's first cable, and its row picked in Cables.
fn cable_shown(h: &mut H) -> CableId {
    show(h, ListsView::Cables);
    let d = doc(h);
    let k = *h
        .state()
        .dialogs
        .reports
        .as_ref()
        .unwrap()
        .cables
        .ids
        .iter()
        .find(|k| d.cables()[*k].cores.iter().any(|c| c.label_str().is_some()))
        .unwrap();
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().cables;
    let i = v.ids.iter().position(|x| *x == k).unwrap();
    v.table.selection.set([i]);
    h.run_steps(8);
    k
}

fn open_core_cell(h: &mut H) -> String {
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().cables;
    let row = v.cores.rows.keys.iter().copied().find(|k| !v.cores.rows.text(*k, "Core").is_empty()).unwrap();
    let core = v.cores.rows.text(row, "Core");
    assert!(v.core_table.start_edit(&v.cores, row, ecad_app::cables::list::COLOUR));
    h.run_steps(6);
    core
}

/// A core of a cable that is there, in the Cores table: its own colour wins over its cable type's, and blank gives it back.
#[test]
fn a_core_of_a_cable_has_it_in_the_cores_table() {
    let (_t, mut h) = demo(Deltas::default());
    let h = &mut h;
    let k = cable_shown(h);
    let of = |h: &mut H, core: &str| {
        doc(h).cables()[&k].cores.iter().find(|c| c.label_str() == Some(core)).unwrap().colours.clone().map(|c| c.to_string())
    };
    let before = head(h);
    let core = open_core_cell(h);
    h.get_all_by_label("Violet").last().unwrap().click();
    h.run_steps(6);
    assert_eq!((head(h), of(h, &core).as_deref()), (before + 1, Some("VT")));
    let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
    let row = v.cores.rows.keys.iter().copied().find(|r| v.cores.rows.text(*r, "Core") == core).unwrap();
    assert_eq!(v.cores.colour(row).as_deref(), Some("VT"), "the list says it at once");
    open_core_cell(h);
    h.get_by_label("As the cable type").click();
    h.run_steps(6);
    assert_eq!(of(h, &core), None);
}

/// The detail of style `id` of `catalogue` in Settings.
fn style_shown(h: &mut H, catalogue: ecad_model::StyleCatalogue, id: &StyleRef) {
    h.state_mut().open_standards(None);
    h.run_steps(3);
    press(h, &format!("ecad.standards.catalogue.{}", catalogue.word()));
    let at = ecad_app::settings::standards::CATALOGUES.iter().position(|c| c.0 == catalogue).unwrap();
    let key = h.state().settings.standards.cats[at].0.key_of(id).unwrap();
    h.state_mut().settings.standards.style_focus = Some(key);
    h.run_steps(5);
}

fn new_type(h: &mut H, catalogue: &str, name: &str, fields: serde_json::Value) -> StyleRef {
    let v = run(h, "setstyle", json!({"catalogue": catalogue, "new": true, "name": name, "fields": fields}));
    serde_json::from_value(v["id"].clone()).unwrap()
}

/// In Settings: the colours of a cable type's cores, one core at a time, and the colour a wire type's line is drawn in,
/// which is one colour.
#[test]
fn the_types_have_it_in_settings() {
    let (_t, mut h) = demo(Deltas::default());
    let h = &mut h;
    let cable = new_type(h, "cable", "Site 3x1", json!({"size": "1", "core_colours": "BN,BU,GN/YE"}));
    style_shown(h, ecad_model::StyleCatalogue::Cable, &cable);
    let cores = format!("{IN_SETTINGS}.core_colours");
    press(h, &format!("{cores}.4"));
    is_the_picker(h, &format!("{cores}.4"));
    mix(h, &format!("{cores}.4"));
    press(h, &format!("{cores}.1"));
    press(h, &format!("{cores}.1.BK"));
    h.query_all_by_label("Apply").find(|n| !n.accesskit_node().is_disabled()).unwrap().click();
    h.run_steps(5);
    let d = doc(h);
    let held = ecad_electrical::styles::cable::type_text(&d, &cable, "core_colours");
    assert_eq!(held.as_deref(), Some("BK,BU,GN/YE,WH/BU/RD"));

    let wire = new_type(h, "wire", "Site wire", json!({}));
    // A wire type's are in Properties beside Wiring ▸ Wire types.
    h.state_mut().open_wire_types();
    h.run_steps(5);
    h.state_mut().settings.wire_types.pick(Some(wire));
    h.run_steps(5);
    let line = format!("{IN_SETTINGS}.line_colour");
    press(h, &format!("{line}.choose"));
    assert!(has_key(h, &format!("{line}.1.WH")) && !has_key(h, &format!("{line}.2.WH")), "a line is one colour");
    press(h, &format!("{line}.RD"));
    assert_eq!(h.state().settings.wire_types.detail.edit, "RD");
}

/// Pictures of the picker on a card, in a list and in Settings, in both themes, and of a line of three colours on the page
/// and on paper (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_picker() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    for (theme, name) in [(ecad_widgets::Theme::DARK, "dark"), (ecad_widgets::Theme::LIGHT, "light")] {
        let deltas = Deltas::default();
        let (_t, mut h) = demo(deltas.clone());
        let h = &mut h;
        h.set_size(vec2(1600.0, 1000.0));
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(theme);
        let w = drawn_wire(h);
        run(h, "setprop", json!({"wire": w.hex(), "key": "colours", "value": "WH/BU/RD"}));
        run(h, "wire", json!({"points": [[60.0, 180.0], [160.0, 180.0]]}));
        let take = |h: &mut H, what: &str| {
            // Past the fade of what has just opened.
            h.run_steps(30);
            drop(shot(h, &deltas, &out.join(format!("{what}-{name}.png"))));
        };
        run(h, "zoom", json!({"mode": "window", "p1": [90, 185], "p2": [130, 210]}));
        h.run_steps(20);
        take(h, "1-three-colours-on-the-page");
        h.state_mut().cad.session.start("wire").unwrap();
        h.run_steps(4);
        press(h, &format!("{CARD}.choose"));
        for part in ["1.WH", "2.BU", "3.RD"] {
            press(h, &format!("{CARD}.{part}"));
        }
        take(h, "2-card");
        h.key_press(Key::Escape);
        h.run_steps(3);
        h.state_mut().cad.session.cancel();
        h.state_mut().cad.session.cancel();
        selected(h, w);
        press(h, &format!("{IN_PROPERTIES}.choose"));
        take(h, "3-properties");
        h.key_press(Key::Escape);
        h.run_steps(3);
        cable_shown(h);
        open_core_cell(h);
        take(h, "4-cores-list");
        h.key_press(Key::Escape);
        h.run_steps(3);
        h.state_mut().open_potentials();
        h.run_steps(6);
        let p = &mut h.state_mut().settings.potentials;
        let k = p.source.rows.iter().position(|r| r.name.as_str() == "24V").unwrap();
        assert!(p.table.start_edit(&p.source, k, potentials::COLOUR));
        h.run_steps(6);
        take(h, "5-settings-potentials");
        h.key_press(Key::Escape);
        h.run_steps(3);
        let cable = new_type(h, "cable", "Site 5x1", json!({"size": "1", "core_colours": "BN,BK,GY,BU,GN/YE"}));
        style_shown(h, ecad_model::StyleCatalogue::Cable, &cable);
        take(h, "6-settings-cable-type");
        press(h, &format!("{IN_SETTINGS}.core_colours.2"));
        take(h, "7-settings-core");
        if name == "dark" {
            for colour in ["colour", "mono"] {
                let path = out.join(format!("8-printed-{colour}.pdf"));
                h.state_mut().cad.run("printbook", json!({"path": path.to_string_lossy(), "scope": {"pages": "11"}, "colour": colour})).unwrap();
            }
        }
    }
}
