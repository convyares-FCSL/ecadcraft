//! What stands on +CP1 of the demo and is set in Properties: a trunking run's type and the enclosure's IP rating and description, as they
//! read on the BOM; and a busbar and a note put there by clicks. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::panel;
use ecad_model::objects::panel::{FacePt, TrunkingType};
use ecad_model::{DeviceId, EnclosureId, PageId, PanelItemId, PanelItemKind};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{doc, take};
use crate::pages::project_workspace::{H, harness};

pub(super) fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// The demo on the layout page of its first enclosure.
pub(crate) fn layout(deltas: &Deltas) -> (tempfile::TempDir, H, EnclosureId, PageId) {
    let dir = tempfile::Builder::new().prefix("ecad panel items ").tempdir().unwrap();
    let mut h = harness(deltas.clone());
    let path = crate::checks::ui::demo_file(dir.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let e = *d.enclosures().keys().next().unwrap();
    let page = ecad_electrical::panel::page_of(&d, e).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.state_mut().fit_sheet();
    // Only the Page card open, so its rows have the column's room.
    for c in ecad_app::shell::cards::Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == ecad_app::shell::cards::Card::Page;
    }
    h.run_steps(8);
    (dir, h, e, page)
}

/// Every row of the BOM in words.
fn bom(h: &mut H) -> Vec<String> {
    let v = run(h, "bom", json!({}));
    let rows = v["rows"].as_array().cloned().unwrap_or_default();
    rows.iter().filter_map(|r| r["description"].as_str().map(str::to_string)).collect()
}

#[test]
fn a_type_and_an_ip_rating_typed_in_properties_are_on_the_bom() {
    let deltas = Deltas::default();
    let (_dir, mut h, e, _) = layout(&deltas);
    let code = ecad_electrical::panel::checks::code(&doc(&mut h), &doc(&mut h).enclosures()[&e]);
    run(&mut h, "enclosure", json!({"location": code, "ip_rating": "IP65", "manufacturer_part_no": "ENC-1"}));
    let _ = take(&h, &deltas, "1-enclosure.png");
    let trunking = |h: &mut H| {
        doc(h).panel_items().iter().find(|(_, it)| it.enclosure == e && matches!(it.kind, PanelItemKind::Trunking { .. })).map(|(id, _)| *id)
    };
    let item = trunking(&mut h).unwrap();
    run(&mut h, "trunking", json!({"item": item.hex(), "type": "custom:Halogen-free", "manufacturer_part_no": "TR-1"}));
    super::right_panel::select_item(&mut h, &item.hex());
    assert!(h.query_by_id("ecad.panel.trunking.type.name").is_some());
    let _ = take(&h, &deltas, "2-trunking.png");
    h.get_by_id("ecad.panel.trunking.type").click();
    h.run_steps(20);
    assert!(h.query_by_label("Slotted").is_some());
    let _ = take(&h, &deltas, "3-types.png");
    let d = doc(&mut h);
    assert!(matches!(&d.panel_items()[&item].kind, PanelItemKind::Trunking { trunking_type: TrunkingType::Custom(_), .. }));
    let said = bom(&mut h);
    assert!(said.iter().any(|w| w.starts_with("Enclosure ") && w.ends_with(" IP65")), "{said:?}");
}

/// Three breakers on a new rail of the plate, their supply points joined by the runs of a busbar; the rail's own page, shown.
fn three_breakers(h: &mut H, e: EnclosureId) -> (PanelItemId, Vec<DeviceId>, DeviceId) {
    let code = panel::checks::code(&doc(h), &doc(h).enclosures()[&e]);
    let overview = panel::page_of(&doc(h), e).unwrap();
    let rail = run(h, "rail", json!({"location": code, "from": [50, 400], "length": 200}))["item"].as_str().unwrap().to_string();
    run(h, "newpage", json!({"title": "Lighting"}));
    let schematic = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(schematic).unwrap();
    h.run_steps(3);
    let breakers: Vec<DeviceId> = [100, 130, 160]
        .into_iter()
        .map(|x| {
            let id = run(h, "place", json!({"symbol": "mcb1", "at": [x, 200]}))["device"].as_str().unwrap().to_string();
            for (key, value) in [("location", code.as_str()), ("size", "18x85x70"), ("mounting", "rail")] {
                run(h, "setprop", json!({"device": id, "key": key, "value": value}));
            }
            DeviceId::parse(&id).unwrap()
        })
        .collect();
    let mut runs = Vec::new();
    for (a, b) in [(100, 130), (130, 160)] {
        runs.push(run(h, "wire", json!({"points": [[a, 210], [b, 210]], "join": false}))["wire"].clone());
    }
    let bar = run(h, "busbar", json!({"wires": runs}))["device"].as_str().and_then(DeviceId::parse).unwrap();
    run(h, "setprop", json!({"device": bar.hex(), "key": "location", "value": code}));
    run(h, "setprop", json!({"device": bar.hex(), "key": "size", "value": "54x14x20"}));
    run(
        h,
        "partset",
        json!({"device": bar.hex(), "manufacturer": "Generic", "manufacturer_part_no": "COMB-1P", "description": "Comb busbar 1-pole", "unit": "m"}),
    );
    for (x, d) in [109, 127, 145].into_iter().zip(&breakers) {
        run(h, "placefootprint", json!({"device": d.hex(), "page": overview.hex(), "at": [x, 400], "rail": rail}));
    }
    run(h, "newpage", json!({"location": code, "rail": rail}));
    let page = *doc(h)
        .page_order()
        .iter()
        .find(|p| matches!(doc(h).pages()[p].kind, ecad_model::PageKind::PanelLayout { view, .. } if !view.is_overview()))
        .unwrap();
    h.state_mut().show_page(page).unwrap();
    h.state_mut().fit_sheet();
    h.run_steps(8);
    (PanelItemId::parse(&rail).unwrap(), breakers, bar)
}

/// Where `at` on the plate is on the page shown, in drawing units.
fn on_plate(h: &mut H, e: EnclosureId, at: FacePt) -> (f64, f64) {
    let d = doc(h);
    let page = h.state().panel.active.unwrap();
    let p = panel::layout::layout(&d, page, &d.enclosures()[&e]).unwrap().to_page(ecad_model::Face::Plate, at).unwrap();
    (p.x, p.y)
}

fn click(h: &mut H, e: EnclosureId, at: FacePt, button: egui::PointerButton) {
    let (x, y) = on_plate(h, e, at);
    let p = crate::canvas::mouse::screen(h, x, y);
    h.event(egui::Event::PointerMoved(p));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: p, button, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(4);
}

fn start(h: &mut H, id: &str) {
    h.state_mut().start_tool(ecad_app::commands::actions::find(id).unwrap());
    h.run_steps(4);
}

fn prompt(h: &H) -> String {
    h.state().cad.session.current_prompt().map(|p| p.display()).unwrap_or_default()
}

/// The devices at the ends of busbar `bar`.
fn ends(h: &mut H, bar: DeviceId) -> Option<(DeviceId, DeviceId)> {
    let d = doc(h);
    panel::busbar_ends(&d, panel::busbar_place(&d, bar)?.1)
}

#[test]
fn a_busbar_and_a_note_are_put_on_the_panel_by_clicks() {
    use ecad_app::shell::cards::Card;
    let left = egui::PointerButton::Primary;
    let deltas = Deltas::default();
    let (_dir, mut h, e, _) = layout(&deltas);
    let (rail, breakers, bar) = three_breakers(&mut h, e);
    for c in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == Card::Device;
    }
    let tag = tag_words(&doc(&mut h), bar);
    let [first, second] = [109.0, 127.0].map(|x| FacePt::new(x, 370.0));
    let bare_rail = FacePt::new(70.0, 400.0);

    start(&mut h, "panel.busbar");
    assert!(prompt(&h).contains(&tag), "it is offered: {}", prompt(&h));
    let _ = take(&h, &deltas, "1-which.png");
    crate::canvas::mouse::type_enter(&mut h, &tag);
    click(&mut h, e, bare_rail, left);
    let _ = take(&h, &deltas, "2-auto-before-the-click.png");
    h.state_mut().cad.session.input(ecad_canvas::Input::Enter).unwrap();
    h.run_steps(6);
    assert_eq!(ends(&mut h, bar), Some((breakers[0], breakers[2])));
    let item = panel::busbar_place(&doc(&mut h), bar).unwrap().0;
    super::right_panel::select_item(&mut h, &item.hex());
    let _ = take(&h, &deltas, "3-auto-properties.png");
    assert!(h.query_by_id("ecad.panel.busbar.length").is_some(), "the Device card says how it lies");

    // Its wheel is a device's, without what its devices decide.
    let on_bar = FacePt::new(109.0, 449.0);
    click(&mut h, e, on_bar, egui::PointerButton::Secondary);
    for slot in ["Edit tag", "Go to drawing", "Show row", "Properties", "Delete"] {
        assert!(h.query_all_by_label(slot).next().is_some(), "{slot}");
    }
    let _ = take(&h, &deltas, "4-wheel.png");
    h.state_mut().shell.tools.wheel = None;

    // Laid again between two devices clicked: none waits now, so it is asked for by its tag.
    start(&mut h, "panel.busbar");
    assert!(prompt(&h).starts_with("New comb busbar"), "{}", prompt(&h));
    h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Tag".into())).unwrap();
    h.run_steps(3);
    crate::canvas::mouse::type_enter(&mut h, &tag);
    for at in [bare_rail, first, second] {
        click(&mut h, e, at, left);
    }
    assert_eq!(ends(&mut h, bar), Some((breakers[0], breakers[1])));
    super::right_panel::select_item(&mut h, &item.hex());
    let _ = take(&h, &deltas, "5-two-picked-ends.png");
    // The other end is picked in Properties, from the devices on the rail.
    h.get_by_id("ecad.panel.busbar.to").click();
    h.run_steps(10);
    let third = tag_words(&doc(&mut h), breakers[2]);
    h.get_all_by_label(&third).last().unwrap().click();
    h.run_steps(10);
    assert_eq!(ends(&mut h, bar), Some((breakers[0], breakers[2])));

    start(&mut h, "panel.note");
    click(&mut h, e, bare_rail, left);
    crate::canvas::mouse::type_enter(&mut h, "Lighting circuits");
    h.state_mut().cad.session.cancel();
    h.run_steps(6);
    assert_eq!(doc(&mut h).panel_items()[&rail].note.as_ref().map(ToString::to_string).as_deref(), Some("Lighting circuits"));
    h.state_mut().cad.session.set_selection(Vec::new());
    // The pointer off the words.
    let away = on_plate(&mut h, e, FacePt::new(200.0, 500.0));
    let p = crate::canvas::mouse::screen(&h, away.0, away.1);
    h.event(egui::Event::PointerMoved(p));
    h.run_steps(6);
    let _ = take(&h, &deltas, "6-note.png");

    // One row on the BOM, as long as the three breakers.
    let rows = run(&mut h, "bom", json!({}))["rows"].as_array().cloned().unwrap();
    let mine: Vec<_> = rows.iter().filter(|r| r["manufacturer_part_no"] == "COMB-1P").collect();
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert!(mine[0].to_string().contains("0.054"), "{mine:?}");
    h.state_mut().open_reports();
    h.state_mut().show_list(ecad_app::shell::ListsView::Reports);
    h.run_steps(12);
    let _ = take(&h, &deltas, "7-bom-row.png");
}

/// A breaker the comb busbar joins, moved to a rail of its own: Checks says that the piece there is not counted, and its row goes to the
/// busbar.
#[test]
fn a_busbar_on_two_rails_is_a_row_in_checks_that_goes_to_it() {
    use ecad_electrical::checks::{Kind, Object};
    let deltas = Deltas::default();
    let (_dir, mut h, e, overview) = layout(&deltas);
    let (rail, breakers, bar) = three_breakers(&mut h, e);
    let code = panel::checks::code(&doc(&mut h), &doc(&mut h).enclosures()[&e]);
    let item = run(&mut h, "panelbusbar", json!({"device": bar.hex(), "rail": rail.hex()}))["item"].as_str().and_then(PanelItemId::parse).unwrap();
    let other = run(&mut h, "rail", json!({"location": code, "from": [50, 150], "length": 200}))["item"].as_str().unwrap().to_string();
    let rows = |h: &mut H| {
        h.state_mut().show_checks();
        h.run_steps(6);
        h.state().panel.checks.rows().iter().filter(|r| r.check.kind == Kind::BusbarTwoRails).cloned().collect::<Vec<_>>()
    };
    assert!(rows(&mut h).is_empty(), "all three on its rail");
    run(&mut h, "removefootprint", json!({"device": breakers[2].hex()}));
    run(&mut h, "placefootprint", json!({"device": breakers[2].hex(), "page": overview.hex(), "at": [109, 150], "rail": other}));
    let found = rows(&mut h);
    let [row] = &found[..] else { panic!("one row: {found:?}") };
    let numbers: std::collections::BTreeMap<_, _> = panel::checks::run_numbers(&doc(&mut h), e).into_iter().collect();
    let said = row.check.which();
    assert!(said.starts_with(&tag_words(&doc(&mut h), bar)), "{said}");
    for r in [rail, PanelItemId::parse(&other).unwrap()] {
        assert!(said.contains(&format!("{} on {code}", numbers[&r].to_lowercase())), "{said}");
    }
    assert_eq!((row.check.object, row.check.page), (Object::PanelItem(item), Some(overview)));
    crate::pages::project_panel::click(&mut h, &ecad_app::checks::panel::row_label(row));
    h.run_steps(4);
    let _ = take(&h, &deltas, "busbar-two-rails-checks.png");
    h.get_by_label("Go to its page").click();
    h.run_steps(8);
    assert!(!h.state().checks_shown());
    assert_eq!(h.state().panel.active, Some(overview));
    let ring = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.display.goto_ring).unwrap()
    };
    assert!(ring.is_some_and(|(page, at, _)| page == overview && Some(at) == row.check.at), "{ring:?}");
    let _ = take(&h, &deltas, "busbar-two-rails-page.png");
}
