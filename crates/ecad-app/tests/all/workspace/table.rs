//! In the app: the Checks, Devices and Terminal blocks column sets on the one table.

use ecad_app::devices::list as devices;
use ecad_app::terminal_strips::plan as connection_points;
use ecad_widgets::table::{Align, Changed, TableSource};
use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use {ecad_app::reports::panel, ecad_app::shell::app::App};

use crate::pages::project_panel::{Deltas, active, build, click, devices_fixture, doc, head, key, new_app, ok, take};

type H = Harness<'static, App>;

/// Edit the cell under the table's cursor: Enter, select all, type `text`, Enter.
fn edit(h: &mut H, label: &str, text: &str) {
    key(h, Key::Enter, Modifiers::NONE);
    let field = h.get_by_label(label);
    field.focus();
    h.run_steps(1);
    h.event(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.event(Event::Text(text.into()));
    h.run_steps(1);
    key(h, Key::Enter, Modifiers::NONE);
    h.run_steps(2);
}

/// Criteria 3 and 4: the Devices table shows the Devices list's rows; a row selects its symbol
/// on the page, a symbol selected on the page selects its row; a tag edited in the table is one
/// `setprop` transaction and patches one row (no rebuild), tinting the tag cell; a commit that
/// touches no device leaves the table untouched.
#[test]
fn devices_table_follows_the_page_and_edits_a_tag_in_one_transaction() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    let (coil, page1, _page2) = devices_fixture(&mut h);
    let d = &h.state().panel.devices;
    let listed: Vec<_> = d.list.entries.iter().map(|e| e.id).collect();
    assert_eq!(d.table.view.visible_keys(), listed, "the same rows as the Devices list");
    assert_eq!(d.source.cell(coil, devices::PAGES).text(&ecad_widgets::table::Words::default()), "1/F1, 2/F1");

    // A row selects its first symbol on its page.
    click(&mut h, "Device -K01: Contactor / relay coil");
    assert_eq!(h.state().panel.devices.selected, Some(coil));
    assert_eq!(active(&mut h), Some(page1));
    let selected = h.state().cad.session.selection();
    assert!(!selected.is_empty(), "the coil is selected on the page");

    // The page's selection selects the row.
    ok(&mut h, r#"place {"symbol":"mcb1","at":[100,0]}"#);
    let q1 = doc(&mut h).components_tagged("-Q01")[0];
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(2);
    h.state_mut().cad.session.set_selection(selected.clone());
    h.run_steps(3);
    assert_eq!(h.state().panel.devices.table.selection.keys().iter().copied().collect::<Vec<_>>(), [coil], "the symbol's row");

    // Edit the tag in the table: one transaction, one patched row, the tag cell tinted.
    let (builds, patches) = (h.state().panel.devices.table.view.builds, h.state().panel.devices.table.view.patches);
    let before = head(&mut h);
    // The breaker's mark in Checks came with its placing, and is tinted still.
    let was = h.state().panel.devices.table.tint.tinted(h.ctx.input(|i| i.time));
    assert!(was.iter().all(|(k, _)| *k == q1), "{was:?}");
    h.state_mut().panel.devices.table.cursor_col = Some(devices::TAG);
    h.state_mut().panel.devices.table.selection.click(coil);
    h.state_mut().cad.session.cancel();
    edit(&mut h, "Edit Tag", "-K07");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(doc(&mut h).components_tagged("-K07"), [coil]);
    assert!(h.query_by_label("Device -K07: Contactor / relay coil").is_some(), "the row follows");
    let t = &h.state().panel.devices.table;
    assert_eq!(t.view.builds, builds, "no rebuild");
    assert_eq!(t.view.patches, patches + 1, "one row patched");
    let tinted = t.tint.tinted(h.ctx.input(|i| i.time));
    assert!(tinted.contains(&(coil, devices::TAG)), "{tinted:?}");
    assert!(tinted.iter().all(|c| c.0 == coil || was.contains(c)), "only the edited row: {tinted:?}");
    take(&h, &deltas, "039-devices-tint.png");

    // A commit that touches no device: nothing done.
    let patches = h.state().panel.devices.table.view.patches;
    ok(&mut h, r#"wire {"points":[[0,60],[40,60]]}"#);
    h.run_steps(3);
    let t = &h.state().panel.devices.table;
    assert_eq!((t.view.builds, t.view.patches), (builds, patches), "a wire touches no device row");
}

/// U3 follow-up: a device row selects all of the device's symbols on the first symbol's page
/// (not only the first), and none of its symbols on other pages. Nothing is recorded.
#[test]
fn a_device_row_selects_all_its_symbols_on_the_page() {
    let mut h = build(new_app(), None);
    let (coil, page1, _page2) = devices_fixture(&mut h);
    // A second symbol of the coil's device on page 1 (the fixture's contact is on page 2).
    let t = h.state_mut();
    let device = coil.hex();
    t.cad.run("place", serde_json::json!({"symbol": "no", "at": [45, 40], "device": device})).unwrap();
    h.run_steps(3);
    let reps: Vec<_> = h.state().panel.devices.source.row(coil).unwrap().entry.symbols.iter().map(|s| (s.rep, s.page)).collect();
    assert_eq!(reps.len(), 3, "{reps:?}");
    let on_page1: Vec<_> = reps.iter().filter(|(_, pg)| *pg == page1).map(|(r, _)| *r).collect();
    assert_eq!(on_page1.len(), 2);
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(2);
    let before = head(&mut h);

    click(&mut h, "Device -K01: Contactor / relay coil");
    assert_eq!(active(&mut h), Some(page1), "the first symbol's page");
    let mut selected = h.state().cad.session.selection();
    selected.sort();
    // Each symbol's own handles on the page now shown.
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let targets: Vec<_> = reps
        .iter()
        .map(|(rep, _)| p.read(&mut t.cad.session, |p, _| ecad_engine::reports::device_list::symbol_target(p, *rep)).unwrap().unwrap())
        .collect();
    let mut expected: Vec<_> = targets.iter().filter(|(pg, _, _)| *pg == page1).flat_map(|(_, _, hs)| hs.clone()).collect();
    expected.sort();
    assert!(targets.iter().filter(|(pg, _, hs)| *pg == page1 && !hs.is_empty()).count() == 2, "both page-1 symbols are drawn");
    assert_eq!(selected, expected, "both symbols on page 1, not the one on page 2");
    assert_eq!(head(&mut h), before, "a selection change records nothing");
}

/// A refused tag edit shows its reason under the cell; the value stays.
#[test]
fn devices_table_shows_a_refusal_under_the_cell() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    let (coil, ..) = devices_fixture(&mut h);
    ok(&mut h, r#"place {"symbol":"mcb1","at":[100,0]}"#);
    click(&mut h, "Device -K01: Contactor / relay coil");
    h.state_mut().panel.devices.table.cursor_col = Some(devices::TAG);
    h.state_mut().cad.session.cancel();
    let before = head(&mut h);
    edit(&mut h, "Edit Tag", "-Q01");
    assert_eq!(head(&mut h), before, "refused: nothing written");
    let refusal = h.state().panel.devices.table.refusal.clone().expect("the refusal is kept for the cell");
    assert_eq!((refusal.key, refusal.col), (coil, devices::TAG));
    assert!(h.query_all_by_label(&refusal.message).count() >= 1, "shown under the cell (and in the properties below): {}", refusal.message);
    assert!(h.query_by_label("Device -K01: Contactor / relay coil").is_some(), "the cell reverts");
    take(&h, &deltas, "039-devices-refusal.png");
}

/// The Checks table lists the Checks tab's rows, in its order, those in a closed row of notes too.
#[test]
fn checks_table_shows_the_checks_rows() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    devices_fixture(&mut h);
    ok(&mut h, r#"wire {"points":[[0,60],[40,60]]}"#);
    click(&mut h, ecad_app::checks::panel::CHECKS_TAB);
    h.run_steps(2);
    let c = &h.state().panel.checks;
    assert!(!c.rows().is_empty());
    let shown: Vec<String> = c.table.view.listed_keys().iter().map(|k| c.source.row_label(*k, &ecad_widgets::table::Words::default())).collect();
    let rows: Vec<String> = c.rows().iter().map(ecad_app::checks::panel::row_label).collect();
    assert_eq!(shown, rows);
    // A commit that adds a check patches it in: no rebuild.
    let builds = c.table.view.builds;
    ok(&mut h, r#"wire {"points":[[0,90],[40,90]]}"#);
    h.run_steps(3);
    let c = &h.state().panel.checks;
    assert_eq!(c.table.view.builds, builds, "patched, not rebuilt");
    assert!(matches!(c.last_change, Some(Changed::Keys(_))), "{:?}", c.last_change);
    assert_eq!(c.table.view.listed_keys().len(), c.rows().len());
    // The rows the edit left alone are known again by comparing them, not by writing each one out.
    assert!(c.source.identified > 0 && c.source.identified < c.rows().len(), "{} of {}", c.source.identified, c.rows().len());
    take(&h, &deltas, "039-checks.png");
}

/// Terminals shows the strip's plan rows; only the terminal is an input; the From side right-aligned, the To side
/// left-aligned; a terminal typed in place is one `terminalblocklabel` transaction, and patches only that strip's
/// rows.
#[test]
fn terminal_blocks_table_types_a_terminal_in_one_transaction() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    ok(&mut h, r#"place {"symbol":"coil","at":[100,220]}"#);
    ok(&mut h, r#"place {"symbol":"coil","at":[150,220]}"#);
    // The far ends land on connection points: each line carries a wire.
    crate::common::points_at(h.state_mut(), &[(100.0, 65.0), (150.0, 65.0)]);
    ok(&mut h, r#"wire {"points":[[100,215],[100,65]]}"#);
    ok(&mut h, r#"wire {"points":[[150,215],[150,65]]}"#);
    ok(&mut h, r#"terminalblocks {"from":[90,170],"to":[160,170]}"#);
    let x1 = doc(&mut h).components_tagged("-X01")[0];
    h.state_mut().show_plan(Some(x1));
    h.run_steps(4);
    let r = h.state().dialogs.reports.as_ref().unwrap();
    assert_eq!(r.tab, panel::Tab::TerminalBlocks);
    let v = &r.connection_points;
    let keys = v.table.view.visible_keys();
    assert_eq!(keys.len(), 2, "two drawn terminals, one row each");
    for c in connection_points::columns(&Default::default(), &Default::default()) {
        let want = match c.id {
            connection_points::IN_TARGET | connection_points::IN_WIRE => Some(Align::Right),
            connection_points::OUT_WIRE | connection_points::OUT_TARGET | connection_points::CABLE | connection_points::CORE => Some(Align::Left),
            _ => None,
        };
        if let Some(a) = want {
            assert_eq!(c.align, a, "{}", c.title);
        }
        // What a terminal is, is set in place; its wires are the drawing's.
        use connection_points::{LABEL, LEVEL, POSITION, RATING, TYPE};
        let set = [POSITION, LEVEL, TYPE, LABEL, RATING].contains(&c.id);
        assert_eq!(c.is_set(), set, "only what a terminal is, is an input: {}", c.title);
    }
    let first = keys[0];
    let target = v.source.cell(first, connection_points::IN_TARGET).text(&ecad_widgets::table::Words::default()).into_owned();
    assert!(target.starts_with("-K0"), "the inside target is read from the wire: {target}");
    let label = v.source.row_label(first, &ecad_widgets::table::Words::default());
    let rebuilds = v.rebuilds;

    // Click the first terminal's cell and type its position in place: one transaction.
    let column = h.get_by_role_and_label(Role::ColumnHeader, "Terminal").rect().center().x;
    let at = eframe::egui::pos2(column, h.get_by_label(&label).rect().center().y);
    h.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(1);
    let before = head(&mut h);
    edit(&mut h, "Edit Terminal", "7");
    assert_eq!(head(&mut h), before + 1, "one transaction: {:?}", h.state().dialogs.reports.as_ref().unwrap().connection_points.table.refusal);
    let (label, _) = crate::pages::project_panel::last_ops(&mut h);
    assert_eq!(label, "Relabel position", "terminalblocklabel's transaction for a position");
    h.run_steps(3);
    let v = &h.state().dialogs.reports.as_ref().unwrap().connection_points;
    assert_eq!(v.rebuilds, rebuilds, "patched, not rebuilt");
    assert!(
        v.table.view.visible_keys().iter().any(|k| v
            .source
            .cell(*k, connection_points::POSITION)
            .text(&ecad_widgets::table::Words::default())
            .contains('7')),
        "the row follows"
    );
    take(&h, &deltas, "039-terminals.png");
}
