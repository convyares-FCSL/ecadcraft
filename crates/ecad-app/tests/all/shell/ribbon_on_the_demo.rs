//! The ribbon's buttons that act on what is shown or picked, on the demo: a report page's list and its rows as a file, Zoom
//! to selection, a power source on its panel, a channel not used, a location from Panels, PLC ▸ Network's three, and
//! Publish's changed pages.

use std::collections::BTreeSet;

use ecad_app::shell::{ListsView, Tab, Workspace};
use ecad_model::{DeviceId, GenKind, PageId, PageKind, Subject};
use ecad_widgets::table::TableSource;
use eframe::egui::OutputCommand;

use super::on_the_demo::{H, button, demo, from_panel, greyed_in_panel, ribbon, ribbon_greyed};
use crate::common::ById;
use crate::pages::project_panel::{doc, ok};

fn at(h: &H) -> (Workspace, Tab) {
    (h.state().shell.state.workspace, h.state().shell.state.tab())
}

/// The demo's page of `kind`, else one added at the end.
fn report(h: &mut H, kind: GenKind) -> PageId {
    let of = |h: &mut H| doc(h).pages().iter().find(|(_, p)| p.kind.generated_kind() == Some(kind)).map(|(id, _)| *id);
    let page = of(h).unwrap_or_else(|| {
        ok(h, &format!(r#"newpage {{"generated":"{}"}}"#, ecad_model::Word::word(kind)));
        of(h).expect("a report page")
    });
    show(h, page);
    page
}

/// Show the parts list's page.
fn parts_list(h: &mut H) -> PageId {
    let of = |p: &ecad_model::Page| p.kind.report() == Some(ecad_model::objects::report::PARTS_LIST);
    let page = doc(h).pages().iter().find(|(_, p)| of(p)).map(|(id, _)| *id).expect("the demo has one");
    show(h, page);
    page
}

fn show(h: &mut H, page: PageId) {
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.state_mut().shell.state.set_tab(Tab::Page);
    h.run_steps(4);
}

/// Click `kind` in Export's list.
fn export(h: &mut H, kind: &str) {
    ribbon(h, "Export");
    button(h, kind).click();
}

/// What Export ▸ CSV puts on the clipboard.
fn copied(h: &mut H) -> String {
    export(h, "CSV");
    for _ in 0..6 {
        h.step();
        let found = h.output().platform_output.commands.iter().find_map(|c| if let OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None });
        if let Some(t) = found {
            return t;
        }
    }
    panic!("Export copies nothing");
}

#[test]
fn a_report_page_opens_the_list_it_is_made_from() {
    let (_tmp, mut h, _) = demo("its-list");
    let homes = [
        (GenKind::TerminalBlocks, (Workspace::Terminals, Tab::Strips)),
        (GenKind::Network, (Workspace::Plc, Tab::Network)),
        (GenKind::Revisions, (Workspace::Release, Tab::Revisions)),
    ];
    for (kind, home) in homes {
        report(&mut h, kind);
        ribbon(&mut h, "Open its list");
        assert_eq!(at(&h), home, "{kind:?}");
    }
    // A report page opens the list nearest to what it lists.
    for (name, home) in [
        ("Parts list", (Workspace::Devices, Tab::PartsList)),
        ("Purchase list", (Workspace::Devices, Tab::PurchaseList)),
        ("Wire list", (Workspace::Wiring, Tab::Wires)),
        ("Cable schedule", (Workspace::Wiring, Tab::Cables)),
        ("Cable types", (Workspace::Wiring, Tab::Cables)),
        ("Connector plan", (Workspace::Wiring, Tab::Connectors)),
        ("Device list", (Workspace::Devices, Tab::Devices)),
        ("Terminal list", (Workspace::Terminals, Tab::TerminalList)),
        ("I/O list", (Workspace::Plc, Tab::IoList)),
        ("Wire types", (Workspace::Wiring, Tab::Wires)),
        ("Fuses", (Workspace::Devices, Tab::Devices)),
    ] {
        ok(&mut h, &format!(r#"newpage {{"report":"{name}"}}"#));
        let page = doc(&mut h).page_order().last().copied().unwrap();
        show(&mut h, page);
        ribbon(&mut h, "Open its list");
        assert_eq!(at(&h), home, "{name}");
    }
    report(&mut h, GenKind::Cover);
    assert!(ribbon_greyed(&h, "Open its list") && ribbon_greyed(&h, "Export"), "a cover has no list and no rows");
}

#[test]
fn a_report_page_gives_its_rows_as_csv_and_excel() {
    let (_tmp, mut h, _) = demo("its-rows");
    parts_list(&mut h);
    let csv = copied(&mut h);
    assert!(csv.lines().count() > 5 && csv.contains("Manufacturer Part No"), "{csv}");
    report(&mut h, GenKind::Contents);
    let csv = copied(&mut h);
    let d = doc(&mut h);
    let title = d.pages()[&d.page_order()[2]].title.to_string();
    assert!(csv.trim_start_matches('\u{feff}').starts_with("Page,Rev,Date,Description,Folder") && csv.contains(&title), "{csv}");
    ok(&mut h, r#"newpage {"report":"Cable schedule"}"#);
    let page = doc(&mut h).page_order().last().copied().unwrap();
    show(&mut h, page);
    export(&mut h, "Excel");
    h.run_steps(6);
    assert!(h.state().dialogs.excel.as_ref().is_some_and(|x| x.path.ends_with("Cable schedule.xlsx")), "the Save as Excel dialog");
}

#[test]
fn zoom_to_selection_fits_what_is_selected() {
    let (_tmp, mut h, _) = demo("zoom-sel");
    let d = doc(&mut h);
    let (rep, page) = d
        .representations()
        .iter()
        .find(|(_, r)| {
            r.form == ecad_model::Form::Symbol && matches!(d.pages()[&r.page].kind, PageKind::Drawn) && matches!(r.subject, Subject::Device(_))
        })
        .map(|(id, r)| (*id, r.page))
        .unwrap();
    show(&mut h, page);
    h.state_mut().shell.state.set_tab(Tab::View);
    h.run_steps(4);
    assert!(ribbon_greyed(&h, "Zoom to selection"), "nothing is selected");
    h.state_mut().goto_symbol(rep).unwrap();
    h.state_mut().shell.state.set_tab(Tab::View);
    h.run_steps(4);
    ribbon(&mut h, "Fit");
    let height = |h: &mut H| h.state_mut().cad.session.state().unwrap().view().height;
    let whole = height(&mut h);
    ribbon(&mut h, "Zoom to selection");
    let near = height(&mut h);
    assert!(near < whole / 2.0, "{near} of {whole}");
    let st = h.state_mut().cad.session.state().unwrap();
    let (centre, picked) = (st.view().center, st.selection.clone());
    let d = h.state().cad.session.doc().unwrap();
    let b = ecad_canvas::doc::entity_bounds(d, d.entity(picked[0]).unwrap(), 0);
    assert!((centre.x - b.min.x).abs() < near && (centre.y - b.min.y).abs() < near, "{centre:?} is not at {b:?}");
}

#[test]
fn a_power_source_goes_to_its_panel() {
    let (_tmp, mut h, _) = demo("source-panel");
    h.state_mut().show_list(ListsView::Power);
    h.run_steps(8);
    assert!(ribbon_greyed(&h, "In Panels"), "no source is picked");
    let d = doc(&mut h);
    let lines: Vec<DeviceId> = h.state().dialogs.reports.as_ref().unwrap().power.current.lines.iter().map(|l| l.key.device).collect();
    let on = |c: &DeviceId| ecad_electrical::panel::footprint_of(&d, *c).is_some();
    let i = lines.iter().position(on).expect("a source on a panel");
    h.state_mut().dialogs.reports.as_mut().unwrap().power.table.selection.set([i]);
    h.run_steps(4);
    ribbon(&mut h, "In Panels");
    assert_eq!(at(&h).0, Workspace::Panels);
    let page = h.state().panel.active.unwrap();
    assert!(d.representations_of(Subject::Device(lines[i])).any(|(_, r)| r.page == page), "its page");
}

#[test]
fn a_picked_channel_is_stated_not_used_and_used_again() {
    let (_tmp, mut h, _) = demo("not-used");
    let n = crate::plc::counts_on_the_demo::node(&mut h, "plccpu", 4);
    crate::plc::counts_on_the_demo::slot(&mut h, &n, "plcdi", 8);
    crate::plc::counts_on_the_demo::pick(&mut h, n);
    let io = |h: &H| h.state().dialogs.reports.as_ref().unwrap().io.source.keys().to_vec();
    assert!(greyed_in_panel(&mut h, "Channels", "Not used"), "no channel is picked");
    let key = io(&h)[0];
    let was = h.state().dialogs.reports.as_ref().unwrap().io.source.row(key).unwrap().not_used;
    h.state_mut().dialogs.reports.as_mut().unwrap().io.table.selection.set([key]);
    h.run_steps(4);
    let before = crate::pages::project_panel::head(&mut h);
    for want in [!was, was] {
        from_panel(&mut h, "Channels", "Not used");
        assert_eq!(h.state().dialogs.reports.as_ref().unwrap().io.source.row(key).unwrap().not_used, want);
    }
    assert_eq!(crate::pages::project_panel::head(&mut h), before + 2, "a step each");
}

#[test]
fn a_location_is_typed_from_panels() {
    let (_tmp, mut h, _) = demo("panels-location");
    h.state_mut().set_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(6);
    ribbon(&mut h, "New location");
    assert_eq!(at(&h), (Workspace::Devices, Tab::Structure));
    for c in "+NEW9".chars() {
        h.event(eframe::egui::Event::Text(c.to_string()));
    }
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(6);
    let d = doc(&mut h);
    let found = ecad_electrical::locations::designations::find(&d, ecad_electrical::locations::designations::Aspect::Location, "+NEW9");
    assert!(found.is_some(), "the location is in the list");
}

#[test]
fn the_network_buttons_add_a_connection_and_go_to_its_fields() {
    let (_tmp, mut h, _) = demo("network-buttons");
    let n = crate::plc::counts_on_the_demo::node(&mut h, "plccpu", 4);
    let cpu = crate::plc::counts_on_the_demo::controller(&mut h, n);
    // The one it came with, taken away.
    h.state_mut().cad.run("networkconnection", serde_json::json!({"device": cpu.hex(), "connection": 1, "remove": true})).unwrap();
    crate::plc::counts_on_the_demo::pick(&mut h, n);
    h.state_mut().shell.state.set_tab(Tab::Network);
    h.run_steps(8);
    assert!(ribbon_greyed(&h, "Network cable") && ribbon_greyed(&h, "Addresses"), "it is on no network yet");
    ribbon(&mut h, "Add network");
    let list = |h: &mut H| doc(h).devices()[&cpu].network_connections.clone();
    assert_eq!(list(&mut h).len(), 1);
    assert_eq!(at(&h), (Workspace::Plc, Tab::Network), "the view stays");
    let id = |f: &str| format!("ecad.inspector.network.1.{f}");
    assert!(h.get_by_id(&id("network")).is_focused(), "its network is next to choose");
    ribbon(&mut h, "Addresses");
    let field = h.get_by_id(&id("address"));
    assert!(field.is_focused());
    field.type_text("192.168.0.10");
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(list(&mut h)[0].address.unwrap().to_string(), "192.168.0.10");
    ribbon(&mut h, "Network cable");
    assert!(h.get_by_id(&id("ports")).is_focused(), "with no port named, the ports are typed first");
    h.get_by_id(&id("ports")).type_text("X1 P1, X1 P2");
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    ribbon(&mut h, "Network cable");
    assert!(h.get_by_id(&id("cable.1")).is_focused());
}

#[test]
fn publish_ticks_only_the_pages_changed_since_the_last_revision() {
    let (_tmp, mut h, _) = demo("changed-only");
    let publish = |h: &mut H| {
        h.state_mut().set_workspace(Workspace::Release);
        h.state_mut().shell.state.set_tab(Tab::Publish);
        h.run_steps(6);
    };
    let ticked = |h: &mut H| -> BTreeSet<PageId> {
        let out = h.state().publish.excluded.clone();
        let d = doc(h);
        d.page_order().iter().copied().filter(|p| !out.contains(&(*p, 0))).collect()
    };
    let bom = parts_list(&mut h);
    publish(&mut h);
    assert!(ribbon_greyed(&h, "Changed only"), "nothing is issued");
    ok(&mut h, r#"revision {"description": "First issue", "drawn": "CVA"}"#);
    ok(&mut h, "issuerevision {}");
    publish(&mut h);
    let all = ticked(&mut h);
    ribbon(&mut h, "Changed only");
    assert_eq!(ticked(&mut h), all, "nothing has changed, so the ticks stay");

    // A relay's description: its pages, and the reports that print it.
    let d = doc(&mut h);
    let relay = *d
        .devices()
        .iter()
        .find(|(c, x)| matches!(x.device_type, ecad_model::DeviceType::Switching(_)) && d.representations_of(Subject::Device(**c)).next().is_some())
        .expect("a relay")
        .0;
    let drawn: BTreeSet<PageId> = d.representations_of(Subject::Device(relay)).map(|(_, r)| r.page).collect();
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"description","value":"Changed since"}}"#, relay.hex()));
    publish(&mut h);
    ribbon(&mut h, "Changed only");
    let now = ticked(&mut h);
    assert!(!now.is_disjoint(&drawn), "a page it is drawn on is ticked: {now:?}");
    assert!(now.contains(&bom), "the BOM prints it");
    assert!(now.len() < all.len(), "{} of {}", now.len(), all.len());
    ribbon(&mut h, "Tick all");
    assert_eq!(ticked(&mut h), all);
}

/// No tab offers a button that waits for something not built, a second way to add a report to the book, or a comparison
/// with a PLC project.
#[test]
fn a_ribbon_offers_no_button_that_was_taken_out() {
    use ecad_app::commands::ribbon::{PageType, all, groups};
    let buttons = |w, tab, page| groups(w, tab, page).iter().flat_map(|g| g.buttons.iter()).collect::<Vec<_>>();
    let gone = ["Detach", "New window", "On the sheet", "Send", "Open 3D", "Open .ecadlib", "Part"];
    let there: Vec<&str> = all().flat_map(|g| g.buttons).map(|b| b.label).filter(|l| gone.contains(l)).collect();
    assert!(there.is_empty(), "{there:?}");
    assert!(buttons(Workspace::Terminals, Tab::Strips, PageType::default()).iter().all(|b| b.label != "Import"));
    assert!(buttons(Workspace::Draw, Tab::Page, PageType::Report).iter().all(|b| b.label != "Insert in book"));
    assert!(buttons(Workspace::Plc, Tab::Cards, PageType::default()).iter().all(|b| b.label != "Compare"));
}

/// Group groups the list shown by a column, in Release ▸ Checks and in Terminals too, where it is the list clicked last.
#[test]
fn group_groups_the_list_shown() {
    let (_tmp, mut h, _) = demo("group");
    h.state_mut().show_list(ListsView::Checks);
    h.run_steps(8);
    let checks = |h: &H| h.state().panel.checks.table.view.group_by();
    assert_eq!(checks(&h), None);
    ribbon(&mut h, "Group");
    assert!(checks(&h).is_some());
    h.state_mut().show_list(ListsView::TerminalBlocks);
    h.run_steps(8);
    let strips = |h: &H| {
        let r = h.state().dialogs.reports.as_ref().unwrap();
        [r.connection_points.table.view.group_by(), r.strip_list.table.view.group_by()]
    };
    for strip in [true, false] {
        h.state_mut().dialogs.reports.as_mut().unwrap().strips_focus = strip;
        h.run_steps(3);
        let before = strips(&h);
        ribbon(&mut h, "Group");
        let after = strips(&h);
        assert_ne!(after[usize::from(strip)], before[usize::from(strip)], "the list clicked last");
        assert_eq!(after[usize::from(!strip)], before[usize::from(!strip)], "and it alone");
    }
}

/// Previous and Next on Release ▸ Checks step through the checks, and nothing there makes, copies or deletes one.
#[test]
fn the_checks_list_has_buttons_for_checks_alone() {
    let (_tmp, mut h, _) = demo("checks-tab");
    h.state_mut().show_list(ListsView::Checks);
    h.run_steps(8);
    assert!(!ribbon_greyed(&h, "Previous") && !ribbon_greyed(&h, "Next") && ribbon_greyed(&h, "Its page"));
    ribbon(&mut h, "Next");
    assert!(!ribbon_greyed(&h, "Next"));
}
