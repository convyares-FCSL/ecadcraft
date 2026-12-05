//! Project ▸ Power: the source tree from the demo, the right panel on a source, the toggles,
//! Heat's empty state, the Checks' Show in Power fix, and Standards ▸ Heat transfer; the switch at the
//! head's left, Heat's table empty under a card, and the Heat panel's values each with their room.

use ecad_app::shell::ListsView;
use ecad_widgets::table::{Cell, TableSource};
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::Deltas;
use crate::pages::project_workspace::{harness, project, show};

#[test]
fn power_shows_the_demos_sources_and_a_source_in_the_right_panel() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    let dir = std::env::temp_dir().join(format!("ecad-power-tab-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    project(&mut h, &dir);
    show(&mut h, ListsView::Power);
    let (keys, q02) = {
        let p = &h.state().dialogs.reports.as_ref().unwrap().power;
        let keys = p.current.keys().to_vec();
        let q02 = keys.iter().copied().find(|k| p.current.cell(*k, ecad_app::power::list::SOURCE).text() == "-Q02");
        (keys, q02)
    };
    assert!(!keys.is_empty(), "the demo has sources");
    let q02 = q02.expect("-Q02 is a source");
    {
        let p = &h.state().dialogs.reports.as_ref().unwrap().power;
        // -Q02 has loads and no rated current.
        assert_eq!(p.current.cell(q02, ecad_app::power::list::CHECK), Cell::Badge("no capacity".into(), ecad_widgets::prim::Tone::Neutral));
        assert!(matches!(p.current.cell(q02, ecad_app::power::list::SOURCE), Cell::Tree { .. }));
        assert!(p.current.columns().iter().any(|c| c.id == ecad_app::power::list::PEAK), "Peak is on by default");
    }
    assert!(h.query_by_label(ecad_app::power::list::TOGGLE_PEAK).is_some(), "the Peak toggle");
    assert!(h.query_by_label(ecad_app::power::list::TOGGLE_DIVERSITY).is_some(), "the Diversity toggle");
    // The copy follows the project, not the frame.
    let copies = h.state().dialogs.reports.as_ref().unwrap().power.copies;
    h.run_steps(4);
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().power.copies, copies);
    // Selecting the row opens the right panel on it, with its sections.
    h.state_mut().dialogs.reports.as_mut().unwrap().power.table.selection.set([q02]);
    h.run_steps(4);
    assert!(!h.state().shell.state.right_collapsed, "the panel opened");
    for title in ["Load", "Feeds"] {
        assert!(h.query_all_by_label(title).next().is_some(), "{title} in the panel");
    }
    assert!(h.query_all_by_label_contains("Peak limit").next().is_some(), "the Capacity section's rows");
    // Peak off drops its column.
    h.state_mut().dialogs.reports.as_mut().unwrap().power.peak = false;
    h.run_steps(4);
    assert!(!h.state().dialogs.reports.as_ref().unwrap().power.current.columns().iter().any(|c| c.id == ecad_app::power::list::PEAK));
    // Heat: the demo has no enclosure.
    h.state_mut().dialogs.reports.as_mut().unwrap().power.mode = 1;
    h.run_steps(4);
    assert!(h.state().dialogs.reports.as_ref().unwrap().power.cards.is_empty());
    // Show in Power (the Checks fix) selects -Q02's row in Current.
    let device = h.state().dialogs.reports.as_ref().unwrap().power.current.lines[q02].key.device;
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::ShowPower(device));
    h.run_steps(4);
    let p = &h.state().dialogs.reports.as_ref().unwrap().power;
    assert_eq!(p.mode, 0);
    assert_eq!(p.selected().map(|l| l.row.source.as_str()), Some("-Q02"));
    assert_eq!(h.state().shell.lists, ListsView::Power);
    // Open Standards ▸ Power (the fix when the heat-transfer table is empty): its catalogue, empty, offers a new entry.
    h.state_mut().open_standards_at(ecad_model::StyleCatalogue::HeatTransfer);
    h.run_steps(4);
    assert!(h.query_by_label("ecad.standards.catalogue.heattransfer").is_some(), "the Heat transfer catalogue");
    assert!(h.query_all_by_label_contains("New heat-transfer entry").next().is_some(), "a new entry is offered");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn heat_with_an_enclosure_shows_its_card_its_empty_table_and_the_switch_at_the_left() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    let dir = std::env::temp_dir().join(format!("ecad-power-heat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    project(&mut h, &dir);
    // +CP1's panel layout page makes its enclosure; no device in it has a dissipation typed.
    let k = h.state_mut().cad.run("place", serde_json::json!({"symbol": "coil", "at": [140, 100]})).unwrap();
    h.state_mut().cad.run("setprop", serde_json::json!({"device": k["device"], "key": "location", "value": "+CP1"})).unwrap();
    h.state_mut().cad.run("newpage", serde_json::json!({"location": "+CP1"})).unwrap();
    show(&mut h, ListsView::Power);
    // The switch sits at the head's left, just after the tabs, not among the actions at the right.
    let tabs = h.query_all_by_role(egui::accesskit::Role::Tab).map(|n| n.rect().right()).fold(f32::MIN, f32::max);
    let switch = h.get_by_label(&format!("{}.current", ecad_app::power::list::MODE)).rect();
    assert!(switch.left() > tabs && switch.left() - tabs < 3.0 * ecad_widgets::tokens::space::L, "the switch at {switch:?}, the tabs end at {tabs}");
    h.state_mut().dialogs.reports.as_mut().unwrap().power.mode = 1;
    h.run_steps(4);
    {
        let p = &h.state().dialogs.reports.as_ref().unwrap().power;
        assert_eq!(p.cards.len(), 1, "+CP1's card");
        // Under a card, the table when empty (a filter, a card with no device) says there is no heat source, not no enclosure.
        assert_eq!(p.heat_table.empty, cadcraft_ui_egui::i18n::t(ecad_app::power::list::EMPTY_HEAT_SOURCES));
    }
    assert!(h.query_all_by_label_contains("No enclosures yet").next().is_none(), "no enclosure-less words beside a card");
    // The card's panel: each value with its room; the faces as lines, the loss per kelvin a row.
    h.state_mut().dialogs.reports.as_mut().unwrap().power.card = Some(0);
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Surface: ").next().is_some(), "the Enclosure section");
    assert!(h.query_all_by_label_contains("The size is set on the panel layout page").next().is_some(), "where the size is set, as a note");
    let _ = std::fs::remove_dir_all(&dir);
}
