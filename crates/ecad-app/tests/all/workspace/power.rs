//! Calculations: the source tree from the demo, the right panel on a source, the ribbon's Peak and Diversity,
//! Heat's empty state, the Checks' Show in Power fix, and Standards ▸ Heat transfer; the ribbon's Power and Heat
//! tabs choosing the view, Heat's table empty under a card, and the Heat panel's values each with their room.

use crate::common::ById;
use ecad_app::shell::ListsView;
use ecad_widgets::table::{Cell, TableSource};
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::Deltas;
use crate::pages::project_workspace::{harness, project, show};

/// The ribbon's control named `label` with `role` (a table may have a column of the same name).
fn ribbon(h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>, label: &str, role: egui::accesskit::Role) -> egui::Rect {
    use egui_kittest::kittest::NodeT;
    h.query_all_by_label(label).find(|n| n.accesskit_node().role() == role).unwrap_or_else(|| panic!("the ribbon's {label}")).rect()
}

/// Click the ribbon's Power or Heat tab, which chooses the view.
fn tab(h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, label: &str) {
    let at = ribbon(h, label, egui::accesskit::Role::Tab).center();
    crate::common::click(h, at);
    h.run_steps(4);
}

#[test]
fn power_shows_the_demos_sources_and_a_source_in_the_right_panel() {
    let tmp = tempfile::Builder::new().prefix("ecad-power-tab-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    project(&mut h, &dir);
    let breaker = crate::canvas::mouse::doc(&mut h).components_tagged("Q03")[0];
    h.state_mut().cad.run("setprop", serde_json::json!({"device": breaker, "key": "rating.current", "value": null})).unwrap();
    show(&mut h, ListsView::Power);
    let (keys, q03) = {
        let p = &h.state().dialogs.reports.as_ref().unwrap().power;
        let keys = p.current.keys().to_vec();
        let q03 =
            keys.iter().copied().find(|k| p.current.cell(*k, ecad_app::power::list::SOURCE).text(&ecad_widgets::table::Words::default()) == "-Q03");
        (keys, q03)
    };
    assert!(!keys.is_empty(), "the demo has sources");
    let q03 = q03.expect("-Q03 is a source");
    {
        let p = &h.state().dialogs.reports.as_ref().unwrap().power;
        // -Q03 (the control circuit breaker) has loads, and its rated current is taken off.
        assert_eq!(p.current.cell(q03, ecad_app::power::list::CAPACITY), Cell::Badge("no capacity".into(), ecad_widgets::prim::Tone::Neutral));
        assert!(matches!(p.current.cell(q03, ecad_app::power::list::SOURCE), Cell::Tree { .. }));
        assert!(p.current.columns().iter().any(|c| c.id == ecad_app::power::list::INRUSH), "Inrush is on by default");
    }
    ribbon(&h, "Inrush", egui::accesskit::Role::Button);
    ribbon(&h, "Diversity", egui::accesskit::Role::Button);
    // The copy follows the project, not the frame.
    let copies = h.state().dialogs.reports.as_ref().unwrap().power.copies;
    h.run_steps(4);
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().power.copies, copies);
    // Selecting the row opens the right panel on it, with its sections.
    h.state_mut().dialogs.reports.as_mut().unwrap().power.table.selection.set([q03]);
    h.run_steps(4);
    assert!(h.state().card_is_open(ecad_app::shell::cards::Card::Device), "the panel opened");
    assert!(h.query_all_by_label("Current drawn").next().is_some(), "Current drawn in the panel");
    assert!(h.query_all_by_label_contains("Boost").next().is_some(), "the Capacity section's typed boost");
    // The ribbon's Inrush off drops the Inrush column.
    h.state_mut().dialogs.reports.as_mut().unwrap().power.inrush = false;
    h.run_steps(4);
    assert!(!h.state().dialogs.reports.as_ref().unwrap().power.current.columns().iter().any(|c| c.id == ecad_app::power::list::INRUSH));
    // Heat: one card per enclosure (the demo's +CP1).
    tab(&mut h, "Heat");
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().power.mode, 1, "the Heat tab shows Heat");
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().power.cards.len(), crate::canvas::mouse::doc(&mut h).enclosures().len());
    // Show in Power (the Checks fix) selects -Q03's row in Current.
    let device = h.state().dialogs.reports.as_ref().unwrap().power.current.lines[q03].key.device;
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::ShowPower(device));
    h.run_steps(4);
    let p = &h.state().dialogs.reports.as_ref().unwrap().power;
    assert_eq!(p.mode, 0);
    assert_eq!(p.selected().map(|l| l.row.source.as_str()), Some("-Q03"));
    assert_eq!(h.state().shell.lists, ListsView::Power);
    // Open the heat table (the fix when the heat-transfer table is empty): its catalogue, empty, offers a new entry.
    h.state_mut().open_catalogue(ecad_model::StyleCatalogue::HeatTransfer);
    h.run_steps(4);
    assert_eq!(h.state().settings.section, ecad_app::settings::Section::Panel, "the table of heat transfer is on Panel and power");
    assert!(h.query_all_by_label_contains("New heat-transfer entry").next().is_some(), "a new entry is offered");
}

#[test]
fn heat_with_an_enclosure_shows_its_card_and_its_empty_table_from_its_tab() {
    let tmp = tempfile::Builder::new().prefix("ecad-power-heat-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    project(&mut h, &dir);
    // +CP1's panel layout page makes its enclosure; no device in it has a heat loss typed.
    let k = h.state_mut().cad.run("place", serde_json::json!({"symbol": "coil", "at": [140, 100]})).unwrap();
    h.state_mut().cad.run("setprop", serde_json::json!({"device": k["device"], "key": "location", "value": "+CP1"})).unwrap();
    h.state_mut().cad.run("newpage", serde_json::json!({"location": "+CP1"})).unwrap();
    show(&mut h, ListsView::Power);
    // The ribbon's Power and Heat tabs choose the view.
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().power.mode, 0, "Power first");
    tab(&mut h, "Heat");
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().power.mode, 1, "the Heat tab shows Heat");
    {
        let p = &h.state().dialogs.reports.as_ref().unwrap().power;
        assert_eq!(p.cards.len(), 1, "+CP1's card");
        // Under a card, the table when empty (a filter, a card with no device) says there is no heat source, not no enclosure.
        assert_eq!(p.heat_table.empty, ecad_canvas::view::i18n::t(ecad_app::power::list::EMPTY_HEAT_SOURCES));
    }
    assert!(h.query_all_by_label_contains("No enclosures yet").next().is_none(), "no enclosure-less words beside a card");
    // The card's panel: each value with its room; the faces as lines, the surface heat transfer a row.
    h.state_mut().dialogs.reports.as_mut().unwrap().power.card = Some(0);
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Surface: ").next().is_some(), "the Enclosure section");
    assert!(h.query_by_label("W x H x D (mm)").is_some(), "its size, typed here");
    // Typing a condition (the first, so the defaults no longer apply) moves no field.
    let limit = h.get_by_label("Inside limit (\u{b0}C)").rect();
    h.state_mut().cad.run("enclosure", serde_json::json!({"location": "+CP1", "ambient": 30})).unwrap();
    h.run_steps(4);
    assert_eq!(h.get_by_label("Inside limit (\u{b0}C)").rect(), limit, "the fields stay where they were");
}

/// The Project workspace at `width` wide, as the app lays its window out, drawn in the interface
/// language the app is set to (as the desktop window draws it).
fn narrow(width: f32) -> egui_kittest::Harness<'static, ecad_app::shell::app::App> {
    let mut h = egui_kittest::Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(egui::vec2(width, 900.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut ecad_app::shell::app::App| {
                let r = ui.ctx().content_rect();
                ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.set_clip_rect(r);
                    ecad_canvas::view::i18n::with_language(t.cad.language(), || {
                        t.logic(&ui.ctx().clone());
                        t.ui(ui);
                    });
                });
            },
            crate::pages::project_panel::rev3_app(),
        );
    h.run_steps(5);
    h
}

/// Every node drawn over one of `keep` (a tab or a switch segment): its rect overlaps it and it is
/// neither `keep` itself nor a container round it.
fn over(h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>, keep: &[egui::Rect]) -> Vec<String> {
    use egui_kittest::kittest::{NodeT, by};
    let mut out = Vec::new();
    for n in h.query_all(by()) {
        let Some(b) = n.accesskit_node().bounding_box() else { continue };
        let r = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
        for k in keep {
            let inside = r.contains_rect(*k) || k.contains_rect(r);
            if !inside && r.intersects(k.shrink(1.0)) {
                out.push(format!("{:?} {:?} {r:?} over {k:?}", n.accesskit_node().role(), n.accesskit_node().label()));
            }
        }
    }
    out
}

/// The painted text inside `area`.
fn painted(h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>, area: egui::Rect) -> Vec<String> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if area.contains(t.pos) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

/// Painted text cut with an ellipsis inside `area`.
fn cut_text(h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>, area: egui::Rect) -> Vec<String> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if area.contains(t.pos) && t.galley.elided => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_head_never_covers_the_tabs_at_any_width() {
    let tmp = tempfile::Builder::new().prefix("ecad-power-head-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::languages::Language;
    let mut h = narrow(820.0);
    project(&mut h, &dir);
    h.state_mut().open_card(ecad_app::shell::cards::Card::Device);
    // 820 px down to 640 px: each step stands for an inspector rail and tool strip that much wider
    // (the languages make them as wide as their words); then 820 px in German.
    for (width, language) in
        [(820.0, Language::English), (760.0, Language::English), (700.0, Language::English), (640.0, Language::English), (820.0, Language::German)]
    {
        h.state_mut().shell.state.language = language;
        h.set_size(egui::vec2(width, 900.0));
        h.run_steps(3);
        for tab in [ListsView::Power, ListsView::Devices] {
            show(&mut h, tab);
            h.run_steps(4);
            // The workspace's ribbon tabs pick the table.
            let keep: Vec<egui::Rect> = h.query_all_by_role(egui::accesskit::Role::Tab).map(|n| n.rect()).collect();
            assert_eq!(keep.len(), h.state().shell_state().workspace.tabs().len(), "{width} {language:?}: every tab is drawn");
            let screen = h.ctx.content_rect();
            assert!(keep.iter().all(|k| screen.contains_rect(*k)), "{width} {language:?} {tab:?}: the tabs and switch are on screen: {keep:?}");
            // Every other node is checked: the actions, the panels, the inspector's rail.
            let o = over(&h, &keep);
            assert!(o.is_empty(), "{width} {language:?} {tab:?}: drawn over the tabs or the switch: {o:#?}");
        }
    }
}

#[test]
fn the_head_puts_a_part_that_does_not_fit_on_the_next_row() {
    use ecad_app::workspace::frame::HeadRows;
    // Tabs 600, switch 120, actions 500 wide; the gap between parts is 16.
    assert_eq!(HeadRows::plan(1300.0, 600.0, 120.0, 500.0), HeadRows::One);
    assert_eq!(HeadRows::plan(900.0, 600.0, 120.0, 500.0), HeadRows::ActionsBelow);
    assert_eq!(HeadRows::plan(700.0, 600.0, 120.0, 500.0), HeadRows::SwitchBelow);
    assert_eq!(HeadRows::plan(560.0, 600.0, 120.0, 500.0), HeadRows::Three);
    // No switch (every tab but Power): two rows at most.
    assert_eq!(HeadRows::plan(560.0, 600.0, 0.0, 500.0), HeadRows::SwitchBelow);
    assert_eq!(HeadRows::plan(1200.0, 600.0, 0.0, 500.0), HeadRows::One);
}

#[test]
fn a_heat_card_shows_each_line_whole() {
    let tmp = tempfile::Builder::new().prefix("ecad-power-card-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let mut h = narrow(1100.0);
    project(&mut h, &dir);
    let k = h.state_mut().cad.run("place", serde_json::json!({"symbol": "coil", "at": [140, 100]})).unwrap();
    h.state_mut().cad.run("setprop", serde_json::json!({"device": k["device"], "key": "location", "value": "+CP1"})).unwrap();
    h.state_mut().cad.run("newpage", serde_json::json!({"location": "+CP1"})).unwrap();
    show(&mut h, ListsView::Power);
    tab(&mut h, "Heat");
    // +CP1 has no heat transfer chosen: its second line is the longest words a card shows.
    let card = h.get_by_id(&format!("{}.+CP1", ecad_app::power::list::CARD)).rect();
    let cut = cut_text(&h, card);
    assert!(cut.is_empty(), "cut on the card: {cut:?}");
    // Each line is one whole sentence with its values in it, not words joined around a value.
    let said = painted(&h, card);
    for line in ["Heat loss 0 W; no heat transfer chosen", ", wall"] {
        assert!(said.iter().any(|t| t.contains(line)), "{line:?} on the card: {said:?}");
    }
    assert!(said.iter().any(|t| t.starts_with("Inside ") && !t.contains(" of \u{2014}") && !t.contains("\u{2014} of")), "{said:?}");
}

#[test]
fn the_power_and_potentials_headings_follow_a_change_of_language() {
    let tmp = tempfile::Builder::new().prefix("ecad-power-language-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::power::list::PowerView;
    use ecad_app::settings::potentials::Potentials;
    use ecad_widgets::table::Column;
    let titles = |c: &[Column]| c.iter().map(|c| c.title.to_string()).collect::<Vec<_>>();
    let mut h = narrow(1600.0);
    project(&mut h, &dir);
    show(&mut h, ListsView::Power);
    // French first: the tables are built in French.
    h.state_mut().language_command("ui.language fr");
    h.run_steps(4);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Heat);
    h.run_steps(4);
    h.state_mut().open_potentials();
    h.run_steps(4);
    // Then German: every heading follows, none is kept from the French build.
    h.state_mut().language_command("ui.language de");
    h.run_steps(4);
    let fresh = ecad_app::text::scope("de", PowerView::default);
    let fresh_potentials = ecad_app::text::scope("de", Potentials::default);
    let potentials = titles(h.state().settings.potentials.source.columns());
    assert_eq!(potentials, titles(fresh_potentials.source.columns()), "the potentials' headings in German");
    // The titles are English data in every build; the table draws them in the language shown.
    let french = ecad_app::text::scope("fr", Potentials::default);
    assert_eq!(potentials, titles(french.source.columns()), "the same English titles in every build");
    let drawn: Vec<String> = h
        .query_all(egui_kittest::kittest::By::new().role(eframe::egui::accesskit::Role::ColumnHeader))
        .filter_map(|n| egui_kittest::kittest::NodeT::accesskit_node(&n).label())
        .collect();
    let supply = ecad_app::text::scope("de", || ecad_app::text::label("Supply").to_string());
    assert!(supply != "Supply" && drawn.contains(&supply), "the potentials' headings drawn in German: {drawn:?}");
    h.state_mut().close_settings();
    show(&mut h, ListsView::Power);
    h.run_steps(4);
    let p = &h.state().dialogs.reports.as_ref().unwrap().power;
    assert_eq!(titles(p.heat.columns()), titles(fresh.heat.columns()), "the heat sources' headings in German");
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Power);
    h.run_steps(4);
    let p = &h.state().dialogs.reports.as_ref().unwrap().power;
    let current = titles(p.current.columns());
    assert_eq!(current, titles(fresh.current.columns()), "the sources' headings in German");
    let drawn: Vec<String> = h
        .query_all(egui_kittest::kittest::By::new().role(eframe::egui::accesskit::Role::ColumnHeader))
        .filter_map(|n| egui_kittest::kittest::NodeT::accesskit_node(&n).label())
        .collect();
    assert!(
        drawn.iter().any(|t| t == "Betriebsmitteltyp") && !drawn.iter().any(|t| t == "Device type"),
        "the sources' headings drawn in German: {drawn:?}"
    );
}
